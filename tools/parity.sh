#!/bin/sh
# End-to-end Cranelift 0.139.1 vs Branelift differential parity harness.
# Builds both `branelift-cli` (Blood) and `tools/cranelift-oracle` (Rust/Cranelift 0.139.1),
# runs the full `.clif` fixture corpus through both, and asserts bit-for-bit parity.
set -eu

SCRIPT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
REPO_ROOT=$(CDPATH= cd -- "$SCRIPT_DIR/.." && pwd)
FIXTURES_DIR="${1:-$REPO_ROOT/tools/cranelift-oracle/fixtures}"

if [ ! -d "$FIXTURES_DIR" ]; then
    echo "parity.sh: error: fixtures directory not found: $FIXTURES_DIR" >&2
    exit 1
fi

EXE_EXT=""
case "$(uname -s 2>/dev/null || echo unknown)" in
    MINGW*|MSYS*|CYGWIN*|Windows_NT)
        EXE_EXT=".exe"
        ;;
esac

PYTHON_BIN=""
for cand in python3 python; do
    if command -v "$cand" >/dev/null 2>&1 && "$cand" -c "import sys" >/dev/null 2>&1; then
        PYTHON_BIN="$cand"
        break
    fi
done
if [ -z "$PYTHON_BIN" ]; then
    echo "parity.sh: error: working python3 or python is required to compare JSON parity reports" >&2
    exit 1
fi

to_native_path() {
    if command -v cygpath >/dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s' "$1"
    fi
}

WORK_DIR=$(mktemp -d "${TMPDIR:-/tmp}/branelift-parity.XXXXXX")
cleanup() {
    rm -rf "$WORK_DIR"
}
trap cleanup EXIT INT TERM

ORACLE_TARGET_DIR="${CARGO_TARGET_DIR:-$WORK_DIR/oracle-target}"
BRANELIFT_BIN="$WORK_DIR/branelift-cli${EXE_EXT}"
ORACLE_BIN="$ORACLE_TARGET_DIR/release/cranelift-oracle${EXE_EXT}"

echo "==> [1/4] Building branelift-cli (release)..."
(cd "$REPO_ROOT" && blood build branelift_cli.main --release -o "$(to_native_path "$BRANELIFT_BIN")")

echo "==> [2/4] Building tools/cranelift-oracle (Cranelift 0.139.1, release)..."
cargo build --release \
    --manifest-path "$(to_native_path "$REPO_ROOT/tools/cranelift-oracle/Cargo.toml")" \
    --target-dir "$(to_native_path "$ORACLE_TARGET_DIR")"

if [ ! -x "$BRANELIFT_BIN" ]; then
    echo "parity.sh: error: built branelift-cli binary missing at $BRANELIFT_BIN" >&2
    exit 1
fi
if [ ! -x "$ORACLE_BIN" ]; then
    echo "parity.sh: error: built cranelift-oracle binary missing at $ORACLE_BIN" >&2
    exit 1
fi

echo "==> [3/4] Running Cranelift 0.139.1 oracle and Branelift parity-corpus on $FIXTURES_DIR..."
ORACLE_X64_JSON="$WORK_DIR/oracle_x64.json"
ORACLE_ARM_JSON="$WORK_DIR/oracle_aarch64.json"
ORACLE_INTERP_DIR="$WORK_DIR/oracle_interp"
BRANELIFT_JSON="$WORK_DIR/branelift_parity.json"
mkdir -p "$ORACLE_INTERP_DIR"
FIXTURES_NATIVE=$(to_native_path "$FIXTURES_DIR")

"$ORACLE_BIN" corpus-run --target x86_64 --opt speed "$FIXTURES_NATIVE" > "$ORACLE_X64_JSON"
"$ORACLE_BIN" corpus-run --target aarch64 --opt speed "$FIXTURES_NATIVE" > "$ORACLE_ARM_JSON"

for f in "$FIXTURES_DIR"/*.clif; do
    base=$(basename "$f")
    case "$base" in
        invalid_*|*verifier_negative*)
            continue
            ;;
    esac
    "$ORACLE_BIN" interpret "$(to_native_path "$f")" > "$ORACLE_INTERP_DIR/${base}.json"
done

BRANELIFT_RC=0
"$BRANELIFT_BIN" parity-corpus "$FIXTURES_NATIVE" > "$BRANELIFT_JSON" || BRANELIFT_RC=$?

echo "==> [4/4] Verifying bit-for-bit parity (Branelift vs Cranelift 0.139.1)..."
"$PYTHON_BIN" - \
    "$(to_native_path "$ORACLE_X64_JSON")" \
    "$(to_native_path "$ORACLE_ARM_JSON")" \
    "$(to_native_path "$ORACLE_INTERP_DIR")" \
    "$(to_native_path "$BRANELIFT_JSON")" \
    "$BRANELIFT_RC" <<'PYEOF'
import json
import math
import os
import struct
import sys

oracle_x64_path, oracle_arm_path, oracle_interp_dir, branelift_path, branelift_rc_str = sys.argv[1:6]
branelift_rc = int(branelift_rc_str)

with open(oracle_x64_path, "r", encoding="utf-8") as fh:
    oracle_x64 = json.load(fh)
with open(oracle_arm_path, "r", encoding="utf-8") as fh:
    oracle_arm = json.load(fh)
with open(branelift_path, "r", encoding="utf-8") as fh:
    branelift = json.load(fh)


def normalize_trap(trap_str):
    if trap_str is None:
        return None
    s = trap_str.strip()
    if s.startswith("user code: "):
        return s[len("user code: "):].strip()
    aliases = {
        "integer division by zero": "int_divz",
        "integer overflow": "int_ovf",
        "heap out of bounds": "heap_oob",
        "stack overflow": "stk_ovf",
        "bad conversion to integer": "bad_toint",
        "unreachable code reached": "unreachable",
    }
    return aliases.get(s.lower(), s)


def value_to_canonical_bits(val_str):
    if ":" not in val_str:
        raise ValueError(f"malformed value string: {val_str!r}")
    ty, raw = val_str.split(":", 1)
    ty = ty.strip()
    raw = raw.strip()
    if ty == "i8":
        return ("i8", int(raw, 0) & 0xFF)
    if ty == "i16":
        return ("i16", int(raw, 0) & 0xFFFF)
    if ty == "i32":
        return ("i32", int(raw, 0) & 0xFFFFFFFF)
    if ty == "i64":
        return ("i64", int(raw, 0) & 0xFFFFFFFFFFFFFFFF)
    if ty == "i128":
        return ("i128", int(raw, 0) & ((1 << 128) - 1))
    if ty == "f32":
        f = float(raw)
        if math.isnan(f):
            return ("f32", "NaN")
        bits = struct.unpack("<I", struct.pack("<f", f))[0]
        return ("f32", bits)
    if ty == "f64":
        f = float(raw)
        if math.isnan(f):
            return ("f64", "NaN")
        bits = struct.unpack("<Q", struct.pack("<d", f))[0]
        return ("f64", bits)
    return (ty, raw.lower())


def parse_hex_bits(hex_str):
    return int(hex_str, 16)


failures = []

if not oracle_x64.get("ok"):
    failures.append(f"Cranelift 0.139.1 oracle x86_64 failed: {oracle_x64.get('failures')}")
if not oracle_arm.get("ok"):
    failures.append(f"Cranelift 0.139.1 oracle aarch64 failed: {oracle_arm.get('failures')}")
if branelift_rc != 0 or not branelift.get("ok"):
    failures.append(f"Branelift parity-corpus failed (exit={branelift_rc}): {branelift.get('failures')}")

ox_files = {entry["file"]: entry for entry in oracle_x64.get("files", [])}
oa_files = {entry["file"]: entry for entry in oracle_arm.get("files", [])}
bl_files = {entry["file"]: entry for entry in branelift.get("files", [])}

if not ox_files or not bl_files:
    failures.append("Zero fixture files compared")

if set(ox_files.keys()) != set(bl_files.keys()):
    failures.append(
        f"Fixture file set mismatch: oracle={sorted(ox_files.keys())} vs branelift={sorted(bl_files.keys())}"
    )

valid_compared = 0
invalid_compared = 0
functions_compared = 0
pre_opt_checks = 0
post_opt_checks = 0
x64_compile_compared = 0
arm_compile_compared = 0
live_x64_compared = 0

for fname in sorted(set(ox_files.keys()) & set(bl_files.keys())):
    ox = ox_files[fname]
    oa = oa_files.get(fname, {})
    bl = bl_files[fname]

    if ox["expected_invalid"] != bl["expected_invalid"]:
        failures.append(
            f"{fname}: expected_invalid mismatch (oracle={ox['expected_invalid']} vs branelift={bl['expected_invalid']})"
        )
        continue

    if ox["expected_invalid"]:
        invalid_compared += 1
        if ox["parse_verify_ok"] or not ox["ok"]:
            failures.append(f"{fname}: oracle failed to reject invalid fixture")
        if bl["parse_verify_ok"] or not bl["ok"]:
            failures.append(f"{fname}: branelift failed to reject invalid fixture")
        continue

    valid_compared += 1

    if not ox["parse_verify_ok"] or not bl["parse_verify_ok"]:
        failures.append(
            f"{fname}: parse/verify mismatch (oracle={ox['parse_verify_ok']}, branelift={bl['parse_verify_ok']})"
        )

    if ox["num_functions"] != bl["num_functions"]:
        failures.append(
            f"{fname}: function count mismatch (oracle={ox['num_functions']} vs branelift={bl['num_functions']})"
        )
    else:
        functions_compared += ox["num_functions"]

    if not ox.get("compile_ok") or not bl.get("x86_64_compile_ok"):
        failures.append(
            f"{fname}: x86_64 compile mismatch (oracle={ox.get('compile_ok')}, branelift={bl.get('x86_64_compile_ok')})"
        )
    else:
        x64_compile_compared += 1

    if not oa.get("compile_ok") or not bl.get("aarch64_compile_ok"):
        failures.append(
            f"{fname}: aarch64 compile mismatch (oracle={oa.get('compile_ok')}, branelift={bl.get('aarch64_compile_ok')})"
        )
    else:
        arm_compile_compared += 1

    interp_path = os.path.join(oracle_interp_dir, f"{fname}.json")
    if not os.path.isfile(interp_path):
        failures.append(f"{fname}: missing oracle interpret JSON at {interp_path}")
        continue

    with open(interp_path, "r", encoding="utf-8") as fh:
        oracle_interp = json.load(fh)
    oracle_res = oracle_interp.get("results", [])

    for phase_name, bl_res in [
        ("pre-opt", bl.get("pre_opt_results", [])),
        ("post-opt", bl.get("post_opt_results", [])),
    ]:
        if len(oracle_res) != len(bl_res):
            failures.append(
                f"{fname} [{phase_name}]: directive count mismatch (oracle={len(oracle_res)} vs branelift={len(bl_res)})"
            )
            continue

        for idx, (o_item, b_item) in enumerate(zip(oracle_res, bl_res)):
            if phase_name == "pre-opt":
                pre_opt_checks += 1
            else:
                post_opt_checks += 1

            if o_item["func"] != b_item["func"]:
                failures.append(
                    f"{fname} [{phase_name}] #{idx}: func mismatch ({o_item['func']} vs {b_item['func']})"
                )
                continue

            o_trap = normalize_trap(o_item.get("trap"))
            b_trap = normalize_trap(b_item.get("trap"))
            if o_trap != b_trap:
                failures.append(
                    f"{fname} [{phase_name}] %{o_item['func']}: trap mismatch (oracle={o_trap!r} vs branelift={b_trap!r})"
                )
                continue

            o_vals = [value_to_canonical_bits(v) for v in o_item.get("values", [])]
            b_vals = [value_to_canonical_bits(v) for v in b_item.get("values", [])]
            if o_vals != b_vals:
                failures.append(
                    f"{fname} [{phase_name}] %{o_item['func']}({o_item['args']}): "
                    f"value mismatch (oracle={o_item['values']} vs branelift={b_item['values']})"
                )

            b_bits = b_item.get("value_bits", [])
            if len(b_bits) == len(o_vals):
                for (_, o_b), b_hex in zip(o_vals, b_bits):
                    if isinstance(o_b, int) and parse_hex_bits(b_hex) != o_b:
                        failures.append(
                            f"{fname} [{phase_name}] %{o_item['func']}: bit pattern mismatch "
                            f"(oracle=0x{o_b:x} vs branelift={b_hex})"
                        )

    # Verify live x86-64 native CPU executions match Cranelift 0.139.1's interpreter bit-for-bit.
    oracle_by_call = {}
    for o_item in oracle_res:
        if o_item.get("trap") is None and len(o_item.get("values", [])) == 1:
            key = (o_item["func"], tuple(value_to_canonical_bits(a) for a in o_item["args"]))
            oracle_by_call[key] = value_to_canonical_bits(o_item["values"][0])

    for live in bl.get("live_x86_64_results", []):
        live_x64_compared += 1
        key = (live["func"], tuple(value_to_canonical_bits(a) for a in live["args"]))
        if key not in oracle_by_call:
            failures.append(f"{fname} [live-x64] %{live['func']}({live['args']}): not found in Cranelift oracle")
            continue
        o_ty, o_bits = oracle_by_call[key]
        b_ty, b_bits = value_to_canonical_bits(live["value"])
        if not live.get("matched") or (o_ty, o_bits) != (b_ty, b_bits):
            failures.append(
                f"{fname} [live-x64] %{live['func']}({live['args']}): native mismatch "
                f"(oracle={o_ty}:{o_bits} vs native={live['value']} bits={live['value_bits']})"
            )
        elif isinstance(o_bits, int) and parse_hex_bits(live["value_bits"]) != o_bits:
            failures.append(
                f"{fname} [live-x64] %{live['func']}: native hex bits mismatch "
                f"(oracle=0x{o_bits:x} vs native={live['value_bits']})"
            )

if valid_compared == 0:
    failures.append("Expected > 0 valid fixtures compared")
if invalid_compared == 0:
    failures.append("Expected > 0 invalid fixtures rejected")
if functions_compared == 0:
    failures.append("Expected > 0 valid functions compared")
if pre_opt_checks == 0 or post_opt_checks == 0:
    failures.append("Expected > 0 interpret directives compared")
if live_x64_compared == 0:
    failures.append("Expected > 0 live x86-64 native CPU executions compared")

print("============================================================")
print("Branelift vs Cranelift 0.139.1 Parity Summary")
print("============================================================")
print(f"  Valid fixtures verified:    {valid_compared}/{oracle_x64['valid_files']}")
print(f"  Invalid fixtures rejected:  {invalid_compared}/{oracle_x64['expected_invalid_files']}")
print(f"  Functions verified:         {functions_compared}/{functions_compared}")
print(f"  Pre-opt run/trap parity:    {pre_opt_checks}/{oracle_x64['interpret_total_checks']}")
print(f"  Post-opt run/trap parity:   {post_opt_checks}/{oracle_x64['interpret_total_checks']}")
print(f"  x86_64 compile parity:      {x64_compile_compared}/{oracle_x64['valid_files']}")
print(f"  aarch64 compile parity:     {arm_compile_compared}/{oracle_arm['valid_files']}")
print(f"  Live x86_64 native CPU:     {live_x64_compared}/{live_x64_compared}")
print("============================================================")

if failures:
    print(f"PARITY FAILED with {len(failures)} error(s):", file=sys.stderr)
    for err in failures:
        print(f"  - {err}", file=sys.stderr)
    sys.exit(1)

print("PARITY PASSED: 100% bit-for-bit match against upstream Cranelift 0.139.1!")
PYEOF
