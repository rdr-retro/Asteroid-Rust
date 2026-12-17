# Android 2.0 (AOSP android-2.0_r1) ported to Rust

Goal (chosen scope): **literal full port** — rewriting the Android 2.0
userspace in Rust so the original APKs run on it, booted under QEMU.
The Linux kernel is kept (it was never part of the 8.43M-line count);
the AOSP tree at `~/android-2.0-aosp` is the reference and is not modified.

This is a multi-year effort (estimated 60–245 person-years for the
first-party code). This workspace is the starting point, built
component by component in dependency order.

## AOSP -> Rust map

| AOSP (2.0_r1) | Rust crate (planned) | Notes |
|---|---|---|
| `prebuilt/android-arm/kernel/kernel-qemu` | unchanged | Goldfish/ARM Linux kernel, booted by QEMU |
| `bionic/` | FFI boundary | Rust std links the platform libc; no pure-Rust libc |
| `system/core/init` + `rootdir/init.rc` | `android-init` | Parses `init.rc`, spawns services, properties |
| `system/core` daemons (`vold`, `installd`, `debuggerd`, `toolbox`…) | one binary crate each | Same socket protocols (`vold`, `installd`) |
| `frameworks/base/libs/binder`, `cmds/servicemanager` | `binder` | Binder wire protocol + service registry |
| `frameworks/base/libs/{ui,surfaceflinger,audioflinger,utils}` | `surfaceflinger`, `audioflinger` | Services behind Binder, HAL via FFI to `hardware/` drivers |
| `hardware/{libhardware,libhardware_legacy,ril,msm7k}` | FFI/HAL boundary | Vendor drivers stay C; Rust calls them |
| `dalvik/vm` + `dalvik/libdex` | `dalvik-vm` | New Dalvik VM in Rust: DEX interpreter first, GC/monitors/JNI emulating Java object semantics |
| `dalvik/libcore` (Apache Harmony core classes) | — | Runs as dex bytecode from `core.jar` on the VM; Rust implements only the native methods (`OSFileSystem`, `Math`, `System`, …), not the Java classes — avoids reimplementing `ArrayList`/`HashMap`/`Calendar` etc. |
| `dalvik/dx`, `dexopt` tools | reimplemented in Rust | Host tools; Cargo replaces GNU Make/`Android.mk` build |
| `frameworks/base` Java framework | — | The original `framework.jar` dex executes on the VM unmodified; Rust provides dex-native overlays for platform services (`SystemClock`, `SystemProperties`, `Binder`, `Parcel`, …) rather than rewriting `Activity`/`View` in Rust. |
| `frameworks/base/services` (`SystemServer`) | `system-server` | AMS, PMS, WMS, … as Rust services registered with Binder |
| `packages/apps/*` | **unchanged** | Original APKs/DEX run on top — that is the point of the port |
| `external/` (SQLite, WebKit, ICU…) | crates/FFI | Third-party C/C++; wrap or use existing Rust crates, do not rewrite |

## Phases

1. **DEX parser** (`crates/dex`, done first): read `classes.dex` exactly
   like `libdex` — header, string/type/proto/field/method ids.
2. **Dalvik VM skeleton**: class loading from DEX, interpreter loop,
   object model + GC, monitors, JNI entry points.
3. **libcore**: boot classes (`java.lang.Object/String/Math`, collections…).
4. **Binder + servicemanager** in Rust (wire-compatible), then
   `system-server` services one by one.
5. **Native daemons** (`init`, `vold`, `installd`, SurfaceFlinger…) in Rust.
6. **Framework**: `android.*` APIs in Rust; boot the original system
   image layout (`/system/framework`, `/system/app`…) in QEMU and run
   the original `packages/apps` APKs.

## QEMU target

- Kernel: `~/android-2.0-aosp/prebuilt/android-arm/kernel/kernel-qemu-armv7`
  (ARMv7, matches the `armv7-linux-androideabi` userland — `kernel-qemu` is ARMv5/ARM926
  and would *not* execute ARMv7 binaries; using it is a latent bug).
  Pending: a bootable ramdisk/rootfs to run a "hello world" on the 2.6.29 kernel and
  confirm the Rust std works on it. `armv7-linux-androideabi` and
  `armv5te-unknown-linux-gnueabi` Rust targets are installed (rust-std
  components) and the workspace compiles for both — verified
  `cargo build --workspace --target armv7-linux-androideabi` and
  `--target armv5te-unknown-linux-gnueabi` (libraries; the `android2-init`
  CLI binary in `crates/init/cli` is built for the host and its e2e tests
  run via `cargo test --manifest-path crates/init/cli/Cargo.toml`).
  Remaining: a C cross-compiler for
  linking (only binutils installed) and a bootable ramdisk/rootfs.
- Userland built as `armv7-linux-androideabi` (Bionic) or static musl
  for the standalone Rust services, packaged in a ramdisk/system image
  following the 2.0 layout.

## Raspberry Pi Zero (ARMv6) Target

**Hardware:** Raspberry Pi Zero v1.2/v1.3 (BCM2835, ARM1176JZF-S, ARMv6, 512MB RAM)

**Rust target:** `arm-unknown-linux-gnueabihf` (ARMv6 with VFPv2 hard float)

**Build status:** Infrastructure complete, cross-compilation ready

### Quick Start (on Linux build machine)

```bash
# Install dependencies
sudo apt-get install -y rustup gcc-arm-linux-gnueabihf qemu-system-arm parted dosfstools e2fsprogs

# Add ARMv6 target
rustup target add arm-unknown-linux-gnueabihf

# Build image
./scripts/build_rpi_image_linux.sh

# Flash to SD card
sudo dd if=output/android-rust-rpi-zero.img of=/dev/sdX bs=4M status=progress conv=fsync
```

### Image Structure

```
android-rust-rpi-zero.img (1GB)
├── BOOT (FAT32, 128MB)
│   ├── bootcode.bin          # GPU bootloader
│   ├── start.elf             # GPU firmware
│   ├── fixup.dat             # GPU memory fixup
│   ├── kernel.img            # Linux kernel (zImage)
│   ├── bcm2708-rpi-zero.dtb  # Device tree
│   ├── config.txt            # Boot configuration
│   └── cmdline.txt           # Kernel command line
└── ROOTFS (EXT4, ~896MB)
    ├── init → /system/bin/android2-init
    ├── sbin/init → /system/bin/android2-init
    ├── system/
    │   ├── bin/
    │   │   ├── android2-init   # Our Rust init (ARMv6)
    │   │   ├── servicemanager  # Placeholder
    │   │   ├── vold            # Placeholder
    │   │   ├── netd            # Placeholder
    │   │   ├── debuggerd       # Placeholder
    │   │   ├── system_server   # Placeholder
    │   │   ├── app_process     # Placeholder
    │   │   ├── adbd            # Placeholder
    │   │   ├── sh              # Shell
    │   │   └── toybox          # Toybox (placeholder)
    │   ├── lib/
    │   ├── framework/
    │   ├── app/
    │   └── etc/
    ├── data/
    ├── cache/
    └── etc/
        ├── init.rc             # Android init script
        ├── fstab
        ├── passwd
        └── group
```

### Required for Full Android Boot

1. **Custom BCM2835 kernel** with Android config (`CONFIG_ANDROID_BINDER_IPC`, `CONFIG_ASHMEM`, etc.)
2. **Binder kernel module** for IPC
3. **Real Android services** (servicemanager, vold, netd, etc.) ported to Rust
4. **Toybox/busybox** for shell utilities
5. **SurfaceFlinger** with VideoCore IV driver
6. **Dalvik VM** integration for DEX execution

See `RPI_ZERO_BUILD.md` for detailed documentation.

## Status

- [x] `android2-dex`: DEX v035 header, string/type/proto/field/method ids,
  class defs, class_data (encoded fields/methods) and code items with tries;
  modified UTF-8. Validated against real files from the AOSP tree
  (`cts/tools/dex-tools/dex/classes.dex`: 46,646 strings, 3,046 classes)
  via `cargo run -p android2-dex --example dexdump -- <file.dex>`.
- [x] `android2-dex::opcode`: full Dalvik opcode/format table and decoder
  mirroring `libdex/InstrUtils.c` (all formats 10x–51l, sign extension,
  invoke reg lists), plus linear disassembly that skips packed/sparse
  switch and array-data payloads. `dexdump <file.dex> <method-substr>`
  disassembles real methods with resolved operands.
- [x] `.odex/dexopt quickened opcodes`: `iget-quick`, `iget-wide-quick`,
  `iget-object-quick`, `iput-quick`, `iput-wide-quick`, `iput-object-quick`,
  `invoke-virtual-quick`, `invoke-virtual-quick/range`, `invoke-super-quick`,
  `invoke-super-quick/range` are mapped to their non-quick equivalents in the
  VM interpreter, so optimized `/system/app` DEX (2.0-era odex images) can
  execute without `UnsupportedOpcode` errors.
- [x] `android2-vm`: interpreter — 32-bit register frames (wide pairs),
  incoming args at the frame tail, fetch/decode/execute loop with step
  limit. Executes const/move (incl. wide), int/long/float/double
  arithmetic (plain, /2addr, lit16/lit8 for int), all numeric
  conversions (Java saturation/NaN semantics), cmp for int/long/
  float/double (Java NaN rules), branches (incl.
  `packed-switch`/`sparse-switch` payload execution), returns,
  `monitor-enter/exit` (reentrant hold counts, **real condvar-based blocking**), plus
  a minimal heap/object model: `const-string/class`, `new-instance`,
  static/instance fields, `check-cast`/`instance-of`, invokes dispatching
  to DEX code or Rust natives (35c and range forms; virtual/interface
  dispatch searches the receiver's hierarchy first — interfaces need
  not be registered — super/direct/static resolve from the method ref;
  method lookup walks superclasses): `PrintStream.print/println/format`,
  `Class.getResourceAsStream` (in-memory resources and classpath dirs via
  `Vm::add_resource`/`add_resource_root`), `InputStream.read([B)`,
  `ByteArrayOutputStream.<init>/write/toString`,
  `String.length/charAt/equals/indexOf/substring/concat/toString`,
  `StringBuilder.<init>/append(String|char|int|bool|float|long|double|char[]|CharSequence(II))/toString`,
  `Object.<init>/toString`,
  `Integer/Long.toString/valueOf/intValue|longValue`,
  `Math.abs/min/max/floor/ceil/sqrt` (Java float min/max NaN and
  signed-zero semantics), extended `Math` (`cbrt`/`expm1`/`log1p`/
`rint` half-even/`IEEEremainder`/`signum`/`ulp`, with `PI`/`E` as
   wide statics), plus `asinh`/`acosh`/`atanh`, `nextDown`/`nextUp`/`nextAfter`, `getExponent`/`scalb` for `D`/`F`, exact-arithmetic methods (`addExact`/`subtractExact`/
   `multiplyExact`/`incrementExact`/`decrementExact`/`negateExact`/
   `absExact`/`toIntExact`/`floorDiv`/`floorMod`/`multiplyHigh` with
   `int` and `long` overloads) that throw `ArithmeticException`
   (`VmError::Arithmetic`) on overflow or division by zero, with
   `floorDiv`/`floorMod` floor semantics and MIN/-1 special cases
   (`floorDiv` throws, `floorMod` returns 0); `Integer`/`Long` bit utilities
  (`bitCount`/`highestOneBit`/`rotate*`/`reverse*`/`signum`…), plus
  `compare`/`max`/`min`/`sum`, unsigned `divideUnsigned`/
  `remainderUnsigned`, exact `addExact`/`subtractExact`/`multiplyExact`/
  `incrementExact`/`decrementExact`/`negateExact`/`absExact` (throw on
  overflow), `Long.toIntExact`, unsigned `parseUnsignedInt`/`parseUnsignedLong`
  (rejects `-`, accepts `+`) and `toUnsignedString` (with radix),
  radix
  `parseInt`/`parseLong`/`valueOf` and `decode`, plus the
  `Integer`/`Long` `MIN_VALUE`/`MAX_VALUE`/`SIZE` statics (wide
  `static` fields now have real 64-bit storage),
  `java.io.FileInputStream/FileOutputStream` backed by real host
  files (missing files raise a catchable `FileNotFoundException`),
  `System.arraycopy`, and bootstrap `java.util.ArrayList`/`HashMap`
  collections (value equality for String/boxed-number keys), arrays
  (`new-array`, `filled-new-array[/range]`, `fill-array-data`,
  `aget*/aput*`, `array-length`) and exceptions: `throw` plus
  VM-raised exceptions (arithmetic, NPE, array bounds, cast, negative
  array size) converted to real Java exception objects
  (`Throwable` hierarchy bootstrapped, `detailMessage` populated) and
  dispatched through tries/catch handlers in the current frame;
  uncaught ones propagate across frames as
  `UncaughtException(handle)` to the catching caller or the host. Executes the real `HelloWorld.main`
  and `ResourceDumper.main` (both the argument and the standard-resource
  branches, dumping the `dalvikExecTest/myResource` entry exactly as the
  AOSP `DalvikExecTest.test_execCreatedJar` driver expects) from the AOSP
  test dex end to end, exercises the String/StringBuilder natives
  and interface dispatch against method refs from the real
  `cts/tools/dex-tools/dex/classes.dex`, and executes complete real
  framework methods from that dex (`android.graphics.Point.toString()`
  → `"Point(3, -7)"`, `android.view.View$MeasureSpec.toString(int)`
  for the UNSPECIFIED/EXACTLY/AT_MOST modes, the latter calling the
  dex's own `getMode`/`getSize` statics), the real
  `android.graphics.Point.<init>(II)V` constructor chaining to the
  `Object.<init>` native plus `Point.set(II)V`, the real
  `android.graphics.Rect.set(IIII)V`/`toString()` and the complete
  real `android.util.SparseArray` class (constructor via
  `ArrayUtils.idealIntArraySize`, `put`/`get`/`size` with
  `System.arraycopy` shifts), the real `android.text.TextUtils.isEmpty`
  and the complete real `android.util.SparseBooleanArray` class, the real
  `android.util.SparseIntArray` and `android.graphics.RectF` classes
  (`RectF(1.5, -2.0, 3.25, 4.0)` via `StringBuilder.append(F)`), real
  `TextUtils.join` (Iterable and Object[] overloads) and
  `TextUtils.lastIndexOf` (through `Object.getClass` + `String.lastIndexOf`),
  the real `android.graphics.PointF` class (its `length()` running through
  the overlaid `FloatMath.sqrt` native),
  the real `android.graphics.PorterDuff$Mode` enum class running its
  own `<clinit>` on first active use (all 16 constants, `$values`,
  `values()` array clone) on top of bootstrapped `java.lang.Enum`
  (`<init>`/`name`/`ordinal`/`toString`/`valueOf`), `TextUtils.equals`, ZIP archives
  read (`ZipInputStream`: stored and deflated entries with CRCs, via a
  Rust inflate) and written (`ZipOutputStream`: stored and DEFLATED
  entries via a Rust fixed-Huffman deflate with `ZipEntry.setMethod`,
   validated externally with Python `zipfile` `testzip()`), `java.util.zip.CRC32` (standard check value), `java.util.zip.Adler32` (known check values), and `GZIPInputStream`/`GZIPOutputStream` (RFC 1952 framing around the raw deflate above, CRC32/ISIZE trailer verified on read; input validated against a Python-`gzip`-produced member; output is fully buffered until finish/close with a zero MTIME), and real
  `android.util.Log.d` dex code executing through the overlaid
  `Log.println` native into the VM output buffer,
  host-file stream round-trips through
  the `java.io.File*Stream` natives, bootstrap `ArrayList`/`HashMap`
  exercised through the host-side `Vm::call_instance` API (the same
  dispatch used by bytecode invokes) including `iterator()`/`entrySet()`
  iteration (`java.util.Iterator`, `HashMap$Entry` getKey/getValue/setValue,
  snapshot semantics, `NoSuchElementException` past the end),
  `BufferedInputStream`/`BufferedOutputStream` wrappers buffering over
  the host streams, `java.lang.Math` trig/`pow`/`exp`/`log`/`hypot`
  natives (bytecode invokes for refs present in `classes.dex`, host-side
  `call_static` for the rest; `Math.random` through a real bytecode
  invoke), `Object`/`Class`/`System` natives (identity hashCode/equals,
  `getClass`, `Class.forName`/`getName`, times, `identityHashCode`),
  numeric parse/boxing for `Integer`/`Long`/`Float`/`Double`/`Boolean`
   with catchable `NumberFormatException`, including Float/Double bit
    conversions (`floatToIntBits`/`floatToRawIntBits`/`intBitsToFloat`/
    `doubleToLongBits`/`doubleToRawLongBits`/`longBitsToDouble`) and
    `isNaN`/`isInfinite`,
   bootstrap `java.lang.Byte`/`java.lang.Short` (primitive-returning
   `parseByte`/`parseShort` incl. radix forms, `decode` via
   `Integer.decode` semantics plus range check, `valueOf` in the
   primitive/String/String+radix forms, `compare`/`compareTo`, boxed `<init>(B)/(S)`,
   `MIN_VALUE`/`MAX_VALUE`/`SIZE` statics, value equality as collection
   keys) and `java.lang.Void` (`TYPE` = the `void` Class object; likewise
   `Byte.TYPE`/`Short.TYPE` are the `byte`/`short` Class objects); all six
   numeric wrappers now extend `java.lang.Number` and expose the full
   `byteValue`/`shortValue`/`intValue`/`longValue`/`floatValue`/
   `doubleValue` family with Java conversion semantics (integer narrowing
   by truncation, float→int/long saturation through the masked cast),
   `Wrapper(String)` constructors for all seven wrappers (catchable
   `NumberFormatException` on bad input; `Boolean(String)` is
   case-insensitive `"true"`), value-based `equals`/`hashCode` on all
   seven wrappers (float/double via canonicalized `*ToBits` semantics:
   NaN equals NaN, `+0.0 != -0.0`), `Boolean.parseBoolean`/`valueOf(String)``Boolean.logicalAnd`/`logicalOr`/`logicalXor`
   (null → false), and every wrapper declares its primitive `TYPE`
   Class object,
   `String.getBytes`, `String([B)`
  constructors, `String.lastIndexOf`, `String.codePointAt`/`codePointBefore`/
   `codePointCount`/`offsetByCodePoints`, `StringBuffer`, `ByteArrayInputStream`,
  reentrant monitor hold counts with catchable
  `IllegalMonitorStateException`, and `java.util.Arrays`
  `sort`/`binarySearch`/`equals`/`toString` (including Object sort via
  `Comparable.compareTo`), `Object.clone` (shallow) plus **real condvar-based**
  `wait`/`notify`/`notifyAll` with timeout support, `Thread.currentThread` (stable
  singleton)/`sleep` (real `std::thread::sleep`)/`yield` (real `std::thread::yield_now`),
  **`Thread.start`/`join`/`interrupt`/`isInterrupted`/`isAlive`** (thread registry with
  simulated execution on join), `System.gc` (real mark-and-sweep GC that
collects unreachable objects and clears weak references),
  `Class.getSuperclass`/`isInstance` and both `forName` overloads,
  the `String.valueOf` overload family with `toCharArray`/`intern`/
  `replace`/`trim`/case conversions/`equalsIgnoreCase`/`startsWith`/
  `endsWith`, the remaining `indexOf`/`lastIndexOf` overloads, the
  `StringBuilder`/`StringBuffer` mutator family (`insert`/`delete`/
  `setCharAt`/`setLength`/`reverse`/`getChars`/`indexOf`), `String.hashCode`,
  `join`/`join` over `Iterable` (Java 8; null elements render as "null",
  NPE on null delimiter/iterable/array; 3 tests in
  `crates/vm/tests/string_join.rs`),
  `indent`/`stripIndent` (Java 12/15 semantics per JDK 17: line splitting,
  whitespace-based indentation, EOL normalization to '\n', trailing
  newline for `indent`, common-indent plus trailing-whitespace removal for
  `stripIndent`; 2 tests in `crates/vm/tests/string_indent.rs`),
`Integer`/`Long` radix rendering (`toHexString`/`toOctalString`/
   `toBinaryString`/`toString(i,radix)` with two's-complement and
   invalid-radix semantics), unsigned `compare`/`parseUnsigned*`/`toUnsignedString`/`divideUnsigned`/
   `remainderUnsigned`, `Arrays.asList` (write-through),
   `Arrays.fill`, `Arrays.copyOf`/`copyOfRange` (primitives and
`Object[]`, with AIOOBE on bad ranges), `Arrays.deepEquals`
    (recursive, cycle-safe, null-aware), `Arrays.deepHashCode` (recursive
    with 31-folding, null-aware), `Arrays.compare`
    (lexicographic; primitives with Java NaN-greatest float/double
    ordering, `Object[]` via `compareTo`), `Arrays.compareUnsigned`
    (Java 9; primitives as unsigned, shorter prefix first),
    `Arrays.mismatch` (Java 9,
   first-mismatch index or `-min-1` for a prefix), `Arrays.sort` with a
   `Comparator`, and primitive `hashCode` (Java element hashes incl.
   Long/Double bit folding, Boolean 1231/1237),
`ArrayList.toArray`/`addAll`/`indexOf`/`lastIndexOf`,
   bootstrap `Collections` statics (`min`/`max` with natural order or a
   comparator, `frequency`/`disjoint`, `singleton`/`singletonList`/
   `singletonMap`/`emptySet`/`emptyMap`/`nCopies`, `copy`/`fill`/`swap`/
   `rotate`/`reverse`/`replaceAll`/`indexOfSubList`/`lastIndexOfSubList`),
  bootstrap `java.time` (`LocalDate`/`LocalTime`/`LocalDateTime`/`Instant`/
  `Duration`/`Period` with java.time factories, getters, `plus*`/`minus*`/`with*`
  arithmetic, comparisons, `equals`/`hashCode`, and ISO-8601 `toString`
  including zero-padded dates, `Period` month-end clamping and `Duration`
  total-nanos equality) — 11 tests in `crates/vm/tests/time.rs`
  (`cargo test -p android2-vm --test time`).
   bootstrap `HashSet` (dedup by value equality, sum hashCode),
  `java.lang.Character` boxing plus classification/conversion statics
   (including `highSurrogate`/`lowSurrogate`/`isSurrogate`/
   `isSurrogatePair`/`isHighSurrogate`/`isLowSurrogate`/
   `isSupplementaryCodePoint`, and `codePointAt`/`codePointBefore`/
    `codePointCount`/`offsetByCodePoints` for `char[]` with surrogate-pair
    handling and bounds checks; 4 tests in
    `crates/vm/tests/character_codepoint_array.rs`)
  with pre-populated constants, host-backed `java.io.File`
  (path queries, `mkdir`/`mkdirs`/`delete`, sorted `list()`),
  `String.split` backed by a Rust mini-regex engine (Pike VM:
  character classes/ranges/negation, `\s`/`\d`/`\w` and negations,
  greedy/lazy `*`/`+`/`?`/`{n,m}` quantifiers, groups/alternation,
  `^`/`$`/`\b` anchors, `(?i)`/`(?s)` flags; invalid patterns raise
  catchable `java/util/regex/PatternSyntaxException`), bootstrap
  `java.util.Date` (epoch-millis `getTime`/`setTime`/`before`/`after`/
  `compareTo`/`equals`/`hashCode`/`toString` in the deterministic GMT zone
  plus the deprecated field getters and lenient setters), and `LinkedList`/`Vector`/`Stack`/
  `Hashtable` bootstraps sharing the `ArrayList`/`HashMap` storage
  (`Vector`/`Stack` have real capacity/increment tracking with the
  original doubling growth, `ensureCapacity` and `trimToSize`;
  `Hashtable` rejects null keys/values with catchable NPE, unlike
  `HashMap`),
  generic `AbstractCollection`/`AbstractList` snapshot methods with the
  original mutators (`add`/`add(int,*)`/`set`/`remove(int)`, and `addAll`
  once it reaches a first element) raising catchable
  `UnsupportedOperationException`, and
  catchable `java/util/EmptyStackException`, `java/util/regex/Pattern`
  and `Matcher` APIs (`compile`/`matcher`/`find`/`matches`/`lookingAt`/
  `group`/`start`/`end`/`reset`/`replaceAll`/`split` with `$0`/`$$`
  expansion — no capturing groups: `group(1)` raises
  `IndexOutOfBoundsException`, match-state misuse raises catchable
  `IllegalStateException`), `String.replaceAll`/`matches`/
  `regionMatches`/`format` (printf-style `%s %d %x %o %f %e %g %c %b %h`
  with flags/width/precision/explicit indexes), `System.getProperty`/
  `setProperty`/`getenv`/`loadLibrary` stubs and `System.exit` as a
  non-capturable host `Exit` error, `Thread` constructors/name and
  `start`/`run`/`join` no-op stubs (single-threaded model),
  `java/lang/ref/WeakReference` (`get`/`clear`, GC treats WeakRef as weak —
referents collectable),
  `HashMap.keySet`/`values` snapshot views and `putAll`, and
  `InputStream.available`/`reset`/`mark` on the in-memory streams,
  bootstrap `java.util.Locale` (language/country/variant, predefined
  constants, default locale, ISO country/language lists),
  `java.util.Calendar` + `java.util.TimeZone` (civil-date field math
  with fixed zone offsets, `add`/`roll`/`set`, leap years),
  `java.nio.ByteBuffer`/`ByteOrder` (allocate/wrap, relative and
  absolute typed access in both endiannesses, scaled views, catchable
   `BufferUnderflow`/`BufferOverflow`), bootstrap `java.util.BitSet`
   (Harmony semantics: 64-bit word capacity growth for `size()`, stale
   `actualArrayLength` bounds for `nextClearBit`, range
   set/clear/flip, `get(from,to)` subranges, `hashCode` fold, catchable
   `IndexOutOfBoundsException`/`NegativeArraySizeException`), bootstrap
   `java.util.TreeMap`/`java.util.TreeSet` (sorted `Vec` storage,
   `Comparator` or natural `Comparable` ordering with Harmony
   `ClassCastException`/`NullPointerException` rules, dedup by
   comparison, `firstKey`/`lastKey`/`first`/`last` with catchable
   `NoSuchElementException`, snapshot range views
   `headMap`/`tailMap`/`subMap`/`headSet`/`tailSet`/`subSet` with
   `IllegalArgumentException` on inverted ranges, `AbstractMap`/
   `AbstractSet` `equals`/`hashCode`, iterator `remove()` write-through,
   plus `Collections.reverseOrder()` backed
   `ReverseComparator[WithComparator]`), bootstrap `java.util.EnumMap`
   /`java.util.EnumSet` plus `Class.getEnumConstants()`/`isEnum()`
   (constants discovered from the initialized enum class's statics and
   ordered by `ordinal()`, Harmony soft-miss vs `NullPointerException`/
   `ClassCastException` key rules, null values counting as mappings,
   `noneOf`/`allOf`/`of`/`copyOf`/`complementOf`/`range` factories with
   `IllegalArgumentException` on inverted ranges/empty non-enum-set
   copies, verified against the real dex enum
   `android.graphics.PorterDuff$Mode` and its `<clinit>`), bootstrap
   `java.util.Observable`/`java.util.Observer` (observer list with
   dedup, changed-flag state machine where `notifyObservers` clears
   the flag before iterating a snapshot, catchable `NullPointerException`
   on `addObserver(null)`, verified through the real dex subclass
   `android.content.ContentQueryMap`), bootstrap `java.util.Formatter`
   (all 14 ctors: internal/external `StringBuilder`, `Locale`s,
   `PrintStream` with catchable NPE on null, `OutputStream`, and
   file-name/`File` via `FileOutputStream`; `format` reuses the
   `String.format` engine (and `String.formatted`, which delegates to it) and appends through
   builder/writer/stream dispatch, `flush`/`close`/`out`/`locale`/
   `ioException`, post-close use raises the new catchable
   `VmError::FormatterClosed` mapped to `FormatterClosedException`;
   also adds the missing `ByteArrayOutputStream.write([B)`), dex-native
   overlay for `android.graphics.Color` (`nativeRGBToHSV`/`nativeHSVToColor`
   replicating Skia's `SkRGBToHSV`/`SkHSVToColor` fixed-point math, so the
   real `RGBToHSV`/`HSVToColor`/`parseColor` bytecode runs unmodified —
   named colors exercise `String.toLowerCase(Locale)`), dex-native overlay
   for `android.graphics.Matrix` (all 41 natives: `native_instance` handles
   are heap objects holding the 3×3 `SkMatrix` in row-major order,
   replicating Skia's `setTranslate`/`setScale`/`setSinCos`/`setRotate`
   (degrees→radians in f32)/`setSkew`, concat-based `pre`/`post` operations
   with Harmony's ordering, `setRectToRect` including its empty-rect
   quirks, `setPolyToPoly` (similarity for 2 points, affine for 3,
   projective solve for 4, singular → `false` with the matrix unchanged),
   adjugate/determinant `invert` with Skia's nearly-zero determinant
   rejection, `mapPoints`/`mapVectors`, `mapRect` with rect-stays-rect
   fast path, `mapRadius` as the mean of the mapped axis lengths, and
   `getValues`/`setValues`), dex-native overlay
   for `android.graphics.Path` (all 37 natives: `mNativePath` handles are
   heap objects holding an SkPath-equivalent verb/point store with the
   Skia fill type, replicating `moveTo`'s replace-last-move rule, the
   automatic `Move(0,0)` insertion, `close` only after line/quad/cubic,
   `addRect`/`addOval` (8-quad form)/`addCircle`, both `addRoundRect`
   forms (xy cubic corners and radii corner arcs), `arcTo`/`addArc` via
   a port of `SkBuildQuadArc` (octant table plus `quad_pt2OffCurve`
   root solve), segment-by-segment `addPath` re-emission,
   `offset`/`transform` with the perspective branch subdividing
   quads/cubics twice before mapping, `computeBounds` as Skia's
   control-point hull (`(0,0,0,0)` for ≤1 point), `isEmpty` (no verbs
   or a single move), unimplemented `isRect` (`false`), and fill type
   preserved across `reset`/`rewind`), dex-native overlay
   for `android.graphics.Region` (all 24 natives including `RegionIterator`:
   `mNativeRegion` handles are heap objects holding canonical disjoint-rect
   lists sorted by `(top,left)` with vertical merging, `op` computed per
   Y-band with interval merge/subtract/intersect replicating SkRegion's
   `UNION`/`INTERSECT`/`DIFFERENCE`/`XOR`/`REVERSE_DIFFERENCE`/`REPLACE`,
   `setPath` rasterized by pixel-center scanline fill with winding/parity
   per fill type (`INVERSE_*` subtracts from the clip), `getBoundaryPath`
   emitting per-rect subpaths, and Parcel round-trip in Skia's flatten
   format — count, bounds, runs terminated by `0x7FFFFFFF`; note this dex's
   `Region` has no `equals` override (identity, inherited from `Object`) and
   no `scale()`, both kept as overlays for 2.0-era sources), dex-native
   overlay for `android.graphics.PathMeasure` (all 9 natives: the JNI pair
   copies the `SkPath`, so the measure holds a snapshot of the verb/point
   store plus the current contour and recomputes `SkPathMeasure`'s segment
   table per call — recursive half-chop subdivision bounded by the
   `quad_too_curvy`/`cubic_too_curvy` heuristics, cumulative chord lengths,
   closeline/`forceClosed` handling through a faithful `SkPath::Iter`
   emulation (auto-close lines, synthesized moves after `close`),
   distance-pinned `getPosTan` with `SkEvalQuadAt`/`SkEvalCubicAt`
   derivatives, `getMatrix` via `setSinCos(tan.y, tan.x)` plus
   post-translate per the POSITION/TANGENT flags, and    `getSegment`
   re-emitting chopped sub-segments into the destination path), dex-native
   overlay for `android.graphics.Paint` (SkPaint defaults, color/alpha/flags
   with `reset()` reapplying `DEV_KERN_TEXT_FLAG`, stroke/text properties,
   deterministic text measurement (`advance = textSize * 0.5 * textScaleX`),
   font metrics, text bounds/path, and `getFillPath` stroking with
   butt/square/round caps and miter-limit/bevel joins), dex-native overlays
   for `android.graphics.Shader` (local matrix, stored only when
   non-identity as in Skia) and its `LinearGradient`/`RadialGradient`/
   `SweepGradient` subclasses (geometry/colors/positions/tile mode in the
   native handle, Skia `EXPAND_1_COLOR` single-color duplication,
   `IllegalArgumentException` on empty colors / non-positive radial radius),
   for `ColorMatrixColorFilter`/`LightingColorFilter`/
   `PorterDuffColorFilter` (copied 20-float matrix / mul+add / color+mode),
   and for `PorterDuffXfermode`/`PixelXorXfermode`/`AvoidXfermode`,
   dex-native overlays for the Paint accessories
   (`CornerPathEffect`/`DashPathEffect` with Skia even-truncation of dash
   intervals/`DiscretePathEffect`/`ComposePathEffect`/`SumPathEffect`/
   `PathDashPathEffect` copying the shape path, `BlurMaskFilter` rejecting
   non-positive radii and `EmbossMaskFilter` storing the normalized light
   direction with byte-clamped ambient/specular, `LayerRasterizer`
   snapshotting paints at `addLayer` time, `PaintFlagsDrawFilter` masked
   with `SkPaint::kAllFlags`, and `ComposeShader` combining two shader
   handles with an xfermode/PorterDuff mode), dex-native overlays for
   `android.graphics.Camera` (Sk3DView transform stack: save/restore,
   translate/rotateX/Y/Z post-multiplying like `SkMatrix3D`, `getMatrix`
   through the fixed SkCamera3D patch projection at 576 units, and
   `dotWithNormal` against the transformed patch normal), for
   `android.graphics.Typeface` (family/style/source in the native handle;
   the <clinit> DEFAULT/BOLD/SANS_SERIF/SERIF/MONOSPACE singletons work,
   null-manager `createFromAsset` yields a null handle as in the JNI glue),
   and for `android.graphics.Interpolator` (a faithful `SkInterpolator`
   port: sorted key frames with stored blends, the Dot14 unit-cubic
   evaluation, FREEZE_START/FREEZE_END pinning, fractional repeat and
   mirroring), dex-native overlays for `android.graphics.Bitmap` (the
   natives present in this dex plus `nativeSetHasAlpha`/
   `nativeCopyPixelsFromBuffer`/`nativePrepareToDraw` from the 2.0
   sources: handle objects hold raw per-config storage — premultiplied
   ARGB_8888, dithered RGB_565/ARGB_4444 conversions replicating Skia,
   ALPHA_8 bytes — with `nativeCreate`/`nativeCopy`/`nativeExtractAlpha`
   building real Java `Bitmap` objects through the dex ctor `(IZ[B)V`,
   PNG `nativeCompress` via the Rust fixed-Huffman deflate, parcel
   round-trip in this dex's wire format (no density field), and
   `copyPixelsToBuffer` honoring the buffer position), for
   `android.graphics.BitmapFactory` (PNG decoding over the Rust inflate:
   all color types, 8/16-bit samples, unfiltering, palette+tRNS; GIF
   first-frame decoding reusing the Movie LZW decoder — frame-local
   color map preferred over the global one, transparent/background
   fill for sub-rectangle frames, per-frame deinterlacing; BMP via a
   faithful port of Skia's `BmpDecoderHelper` — 1/4/8bpp palettes,
   16bpp bitfield masks, 24/32bpp, RLE4/RLE8, bottom-up and top-down
   rows; JPEG via a faithful port of libjpeg's sequential Huffman
   decoder as configured by Skia — `JDCT_IFAST` AAN IDCT with the
   jdct.h `DESCALE`-rounded quantizer scaling, masked range-limit
   table, nearest (non-fancy) upsampling and jdcolor's fixed-point
   YCbCr→RGB conversion, restart markers supported, while
   progressive/arithmetic/4-component files decode to null;
   `inJustDecodeBounds` fills `outWidth`/`outHeight`/`outMimeType`
   with the detected format's MIME type, `inPreferredConfig` RGB_565
   converts, `inSampleSize` nearest-samples; `nativeDecodeStream`
   drains the stream through `read([B)I`; `decodeFileDescriptor`
   reads the whole descriptor from offset 0 and restores its file
   position afterwards (through a new `MemoryFile`
   `native_get_mapped_size` native that reports every descriptor as
   non-ashmem, `-1`, the branch the Java wrapper takes for regular
   files); `decodeFile` already works through the existing
   FileInputStream + stream path; PNG `npTc` ninepatch chunks are
   attached to the decoded Bitmap's `mNinePatchChunk` in device
   byte order (the `NinePatchPeeker` deserialize + `fileToDevice`
   conversion); `PixelFormat`'s two natives replicate the
   libui/pixelflinger format table (`getPixelFormatInfo` throws
   `IllegalArgumentException` for invalid formats) and
   `Options.requestCancel` is a registered no-op; asset decode
   returns null (no AssetManager asset store in the VM yet)),
   and for `android.graphics.BitmapShader` (pixel snapshot with per-axis
   CLAMP/REPEAT/MIRROR tile modes; out-of-range modes raise
   `IllegalArgumentException`), and for `android.graphics.Canvas`
   (raster subset covering all 68 natives in this dex: `initRaster`/
   `initGL` handles bound to a target bitmap, CTM ops
   translate/scale/rotate/skew/concat with Skia `pre*`
   post-multiplication, `getMatrix`/`setMatrix`, save/restore/
   restoreToCount/getSaveCount and saveLayer(+Alpha) counts (layers are
   not isolated), device-space clip rects honoring `Region.Op`
   REPLACE/INTERSECT/UNION/DIFFERENCE plus `clipPath`/`clipRegion`
   bounding boxes, `getClipBounds` and bbox-based `quickReject`, and
   point-sampled rasterization — inverse CTM per pixel center — for
   drawColor/drawARGB/drawRGB/drawPaint, Rect/RoundRect/Circle/Oval/Arc,
   Line/Point/Points/Lines, Path (winding/even-odd fill and
   distance-based stroke) and Bitmap in its point, Rect/RectF-scaled,
   colors-array and matrix forms, all blended in premultiplied space
   with PorterDuff CLEAR..XOR (unhandled modes fall back to SRC_OVER);
   text glyphs, bitmap meshes, vertices and GL canvases are accepted
   no-ops, and paint shaders, stroke caps/joins and arc chords are
   approximated), for `android.graphics.NinePatch` (Res_png_9patch
   chunk parsing: `isNinePatchChunk`/`validateNinePatchChunk` with a
   catchable `RuntimeException` on short chunks, `nativeDraw` in its
   Rect/RectF forms mapping fixed/stretch segments with per-cell color
   hints — 0 transparent, 1 sampled, otherwise solid — through the
   same raster path as direct draws, and `nativeGetTransparentRegion`),
   and for `android.graphics.Picture` (structured `CanvasOp` recording
   replayed under the target canvas CTM/clip instead of the Skia binary
   `SkPicture` format: `nativeBeginRecording`/`nativeEndRecording`,
   playback via `nativeDraw`/`drawPicture`, the copy constructor, and a
   serialized stream form with magic `A2P1` through
   `nativeCreateFromStream`/`nativeWriteToStream`), dex-native overlay
   for `android.graphics.Movie` (all 8 natives: a Rust GIF/LZW decoder
   faithful to giflib — prefix/suffix table with giflib's exact
   code-width growth rule — driving a bug-compatible `SkGIFMovie`:
   global color map preferred over frame-local maps, frame offsets
   ignored with the raster copied linearly into logical-screen size,
   deinterlace keyed to the last frame's interlace flag (giflib's
   `Image` after `DGifSlurp`), first-GCE delay / last-GCE-with-flag
   transparency, `isOpaque` always false, stamp mismatch decodes to
   null while a broken body yields a zero-info movie; `draw` honors
   the paint's PorterDuff mode through the canvas rasterizer) — the
   real `ColorMatrix` dex math (scale/saturation/rotate/concat) executes
   unmodified on top, completed bootstrap
   `java.util.Properties` (`Properties(Properties)` defaults chain consulted
   by `getProperty` with String-only values, `setProperty` returning the
   previous value with Hashtable null rules, `load(InputStream)` as a literal
   port of Harmony's state machine — comments, `=`/`:`/whitespace separators,
   escapes including `\uXXXX`, line continuation, `IllegalArgumentException`
   on bad unicode escapes — `store`/`save` with Harmony's `dumpString`
   escaping, ISO-8859-1 output, `ClassCastException` on non-String
   entries (`save` swallows only I/O errors), `propertyNames` as the
   defaults-including union, and `list(PrintStream|PrintWriter)` with
   40-char truncation; snapshot iterators also answer the
   `Enumeration` protocol `hasMoreElements`/`nextElement`), completed
   `java.util.LinkedHashMap` (insertion/access-order iteration backed by
   the entry list, `accessOrder` ctor flag with Harmony `makeTail`
   semantics on `get` and on `put` of an existing key, `putAll` routed
   through `put`, ctor capacity/load-factor validation with catchable
   `IllegalArgumentException`, `(Map)` copy ctor, and the
   `removeEldestEntry` hook consulted before inserting a new entry —
   verified with a synthetic dex subclass that always evicts the eldest),
   `java.util.LinkedHashSet`, and the missing
   `HashSet`/`LinkedHashSet(Collection)` ctors (dedup in iteration
   order), `java.util.IdentityHashMap` (identity (`==`) key and value
   comparison per Harmony — including identity-based `containsValue` —
   null key allowed, `(I)` ctor rejecting negative capacity with catchable
   `IllegalArgumentException`, `(Map)`/`putAll` copying by identity, and
   snapshot `keySet`/`values`/`entrySet` views whose `contains` is also
   identity-based), and `java.lang.Class`
   reflection (`newInstance`, `getMethod`/`getConstructor`/`getField`
   and families, `Method.invoke`, `Field` get/set, `isAssignableFrom`),
   `java.lang.reflect.Proxy.newProxyInstance`/`getInvocationHandler` and
   `InvocationHandler.invoke` (phase-1 stubs enabling the Binder/AIDL
   proxy mechanism without `NoSuchMethod`),
   `java.lang.reflect.Modifier` with 12 static final int constants
   (PUBLIC, PRIVATE, PROTECTED, STATIC, SYNCHRONIZED, VOLATILE,
   TRANSIENT, NATIVE, INTERFACE, ABSTRACT, STRICT),
   `java.lang.Package` with `getName`/`getSpecificationVersion`/
   `getImplementationVersion`/`getImplementationTitle` phase-1 stubs,
   `java.lang.Process` with `exit`/`waitFor`/`destroy`/stream accessors,
   `java.lang.SecurityManager` with `checkPermission` phase-1 stub,
   `java.lang.ClassLoader` with `loadClass`/`findClass`/`findLoadedClass`/
   `defineClass`/`getParent` phase-1 stubs,
   `java.lang.ProcessBuilder` with `start`/`command` phase-1 stubs,
   `java.lang.RuntimePermission` with `implies` phase-1 stub,
   `java.security.Permission` with `getName`/`implies`,
   `java.lang.reflect.ReflectPermission` with `getName`/`implies`,
   `java.io.FilePermission` with `getName`/`implies`,
   `java.lang.Shutdown` with `run` phase-1 stub,
   `java.io.SerializablePermission` with `getName`/`implies`,
   `java.io.ObjectStreamClass` with `lookup`/`getSerialVersionUID`
   phase-1 stubs,
   `java.util.ServiceLoader` with `load`/`iterator` phase-1 stubs,
   `java.util.Objects` with real `requireNonNull` (throws `NullPointerException`
   on null, returns the argument)/`requireNonNullElse`/`isNull`/`nonNull`/
   `equals`/`hashCode`/`toString` (null-safe, delegating to `Object`) plus
   `checkIndex`/`checkFromIndexSize`/`checkFromToIndex` (throw
   `IndexOutOfBoundsException` out of range) `hash` (varargs), and `hashCode`/`equals` that dispatch to the class override (parity with `Arrays.hashCode`/content equality),
   `java.lang` interfaces: Runnable, Cloneable, Serializable, Comparable,
   CharSequence, Appendable, Readable registered with abstract methods,
   `java.lang` inner/derived classes: InheritableThreadLocal (extends
   ThreadLocal with childValue), Thread$UncaughtExceptionHandler
   (uncaughtException abstract), ProcessBuilder$Redirect (toString),
  bootstrap `java.util.Random` (the exact 48-bit LCG: seeded
  `nextInt`/`nextLong`/`nextDouble` sequences match reference values,
  polar-method `nextGaussian` with buffered spare), bootstrap
  `java.util.UUID` (value equality/ordering, RFC 4122 formatting and
  parsing, v3 name-based via a Rust MD5, v4 random from the VM rng,
  v1 timestamp/clockSequence/node accessors) and
  `java.security.SecureRandom` (inherits the `Random` LCG; `nextBytes`
  from the VM rng, `getInstance` accepts any algorithm name),
  `Throwable` constructors in all four arities inherited by every
  bootstrap exception/Error class (`getMessage`/`getCause`/`toString`),
  overlays for dex-native `android.os.SystemClock` (monotonic
  elapsed/uptime) and `android.os.SystemProperties` (backed by the
  `System` property store), a bug-compatible port of
  `android.os.Base64Utils.decodeBase64Native` (dropbear/libtomcrypt
  semantics: out-of-alphabet bytes skipped, `=` only as final
  padding, length derived from the raw input with zero padding,
  and errors memset the result array with `-result` instead of
  throwing), a faithful port of `android.os.StatFs` (the seven
  natives of `android_os_StatFs.cpp` over a real host `statvfs()`:
  `getBlockSize`/`getBlockCount`/`getFreeBlocks`/
  `getAvailableBlocks` return the `f_bsize`/`f_blocks`/`f_bfree`/
  `f_bavail` words truncated to `jint`, `native_restat` on a null
  context raises `NoSuchFieldException`, and a failed `statfs()`
  clears the   context and raises catchable
  `IllegalArgumentException`), a port of `android.util.EventLog`
  (the five dex natives over an in-memory `/dev/log/events`: records
  are stored as complete kernel `logger_entry` + payload matching
  `android_util_EventLog.cpp`/`__android_log_bwrite` byte layouts
  and writev return counts, `readEvents` materializes real dex
  `EventLog$Event` objects whose Java `getData()` decode — nested
  `List`s included — runs unmodified on the bootstrapped
  `ByteBuffer`/`ByteOrder`), the four `android.os.FileUtils`
  natives over host `stat(2)` (`getFileStatus` fills the
  `FileStatus` fields — `rdev` never set, exactly as the JNI —
  and returns a boolean; `getPermissions`/`setPermissions` return
  `errno`, chowning only when uid/gid ≥ 0; `getFatVolumeId` issues
  the Linux VFAT ioctl, −1 elsewhere), plus interpreter
  `iget-wide`/`iput-wide` now round-tripping both words of long
  instance fields (previously only the low word moved), the eight
  `android.security.Md5MessageDigest`/`Sha1MessageDigest` natives
  with the JNI context lifecycle (init allocates, update
  auto-inits on a null context and rejects a null array with
  `IllegalArgumentException`, digest finalizes and frees, reset
  frees; MD5 reuses the one-shot core, SHA-1 is a new FIPS 180-1
  core — both verified against the RFC 1321 / FIPS example vectors
  through the dex `MessageDigest.getInstance` factory; the
  `java/security/NoSuchAlgorithmException` chain is now
  bootstrap-registered), the nineteen `android.os.Process`
  natives (host `getpid`/`gettid`/`getpriority`/`setpriority`/
  `kill`/`setuid`/`setgid`/`clock_gettime`/`getpwnam`/`getgrnam`
  FFI with the JNI errno→exception mapping for priorities,
  `getFreeMemory`/`getPss` over Linux `/proc` with the JNI
  failure values elsewhere, faithful ports of the
  `parseProcLineArray` mode language behind `readProcFile` and
  of `readProcLines`/`getPids` — capacity growth, live-array
  reuse and −1 padding included; `supportsProcesses()` is false
  because libbinder's driver FD is never opened in the VM, which
  also short-circuits `setOomAdj` exactly as the JNI guards it),
  a port of `android.text.AndroidCharacter` (the three natives
  over `CharacterData.h` tables converted into
  `crates/vm/src/unicode_data.rs` with the `findCharacterValue`
  lookup ported verbatim from `libs/utils/Unicode.cpp` —
  directionality, surrogate-pair stamping in
  `getDirectionalities`, and mirrored-char substitution in
  `mirror`/`getMirror`, JNI bounds guards included), six of the
  nine `android.os.Debug` natives (`getNativeHeapSize`/
  `AllocatedSize`/`FreeSize` from glibc `mallinfo()` on Linux,
  −1 where the JNI has no `HAVE_MALLOC_H`; `getMemoryInfo` with
  the smaps category parser ported from `android_os_Debug.cpp`
  — dalvik/native/other PSS and dirty pages, guard-page skip and
  the C variable carry-over between mappings intact, zeroed
  stats when smaps is unreadable; binder transaction counters
  from `/proc/binder/stats`, −1 when absent. The three binder
  object counters stay deferred: they enumerate libbinder's
  global registries, which the VM does not model yet), plus the
  three `android.opengl.Visibility` natives (complete ports of
  `util.cpp` and `poly_clip.cpp`: bounding sphere over the
  position bounding box, frustum sphere culling against planes
  extracted from the MVP matrix, and triangle visibility against
  the homogeneous clip frustum; `ArrayHelper::check` guards
  mirrored as catchable `IllegalArgumentException`s carrying the
  JNI messages, trailing partial-triangle indices ignored per
  the Java contract), plus the six
  `android.content.res.StringBlock` natives (direct port of
  `android_util_StringBlock.cpp` over `ResStringPool`: the token
  is a `RustStringPool` object holding the copied chunk;
  `setTo` validation at create — header/chunk sizes, offset
  tables, pool terminators, trailing style END — maps to
  catchable `IllegalArgumentException`, out-of-range create
  slices and string indexes to `IndexOutOfBoundsException`, and
  zero/destroyed tokens to `NullPointerException`; sorted pools
  binary-search with the `strzcmp16` prefix quirk, unsorted ones
  scan from the back, misses return −2), plus the three
  `android.opengl.GLUtils` natives (`nativeClassInit` and the
  `texImage2D`/`texSubImage2D` helpers ported from `util.cpp`:
  per-config defaults for negative format/type, the
  `checkFormat` switch with its fallthrough — 16-bit types also
  pass for A8/ARGB_8888, byte data also passes for Index8 —
  and palette rejection in `texSubImage2D` only when the format
  default resolves to it. The GL uploads are no-ops because the
  VM has no GL context, which matches the JNI's observable
  return codes), plus the five
  `android.database.sqlite.SQLiteDebug` natives (port of
  `android_database_SQLiteDebug.cpp`: pager stats and the three
  sqlite-heap getters return the exact zeros the JNI produces
  with no SQLite database open — an invariant here, as the VM
  never opens one — zeroing the `PagerStats` fields, and
  `getHeapDirtyPages` replays the C `/proc/self/smaps` parser
  on Linux, `/tmp/sqlite-heap` latch included, `[0, 0]`
  elsewhere), plus the three `android.os.Exec` natives (direct
  FFI port of `termExec.cpp`'s subprocess creation onto the
  host pty: `open("/dev/ptmx")` + `grantpt`/`unlockpt`/`ptsname`,
  `fork` with the child only ever calling
  `setsid`/`open`/`dup2`/`execl`/`_exit(-1)` on strings copied
  before the fork, JNI String8 low-byte truncation and
  null-string → null-`char*` semantics preserved — a missing
  binary still yields a live pty master, its pid in the array
  and 255 from `waitFor`; `setPtyWindowSize` issues the host
  `TIOCSWINSZ` ioctl; off-Unix hosts get failure-shaped stubs),
  plus the four `android.os.FileObserver$ObserverThread` natives
  (port of `android_util_FileObserver.cpp`: real inotify FFI on
  Linux — `init`, `startWatching`, `stopWatching` and the
  `observe` loop replaying the C 512-byte event-buffer walk
  with EINTR retry and per-event `onEvent(wd, mask, name)`
  callbacks — and the exact no-inotify branches everywhere
  else: `init` → −1, `startWatching` → −1, `observe` returns
  at once, `stopWatching` a no-op),
  plus `String([C)`/`String([CII)` ctors and
  `String.getChars` — together enough to run the real
  `org.apache.http.util.CharArrayBuffer`/`ByteArrayBuffer` bytecode
  end to end, an overlay for the 34 dex-native `android.os.Parcel`
  methods in the exact Android wire format (aligned LE words,
  UTF-16 strings, flat binder/FD objects, catchable `SecurityException`
  from `enforceInterface`) — the real `Parcel.obtain()` pooling and
  `Bundle` parcel round-trips execute unmodified — plus
  `java.util.Collections` unmodifiable/synchronized wrappers
  (collection/list/set/map, RandomAccess-aware list variants, live
  views whose mutators raise catchable `UnsupportedOperationException`)
  plus static `addAll`/`binarySearch`/`emptyList`/`shuffle`/`sort`,
  `Iterator.remove` on ArrayList/HashSet/Vector/`HashMap` entrySet
  iterators (catchable `IllegalStateException` before `next`/on double
  remove, `UnsupportedOperationException` on unmodifiable wrappers and
  snapshot views), and bootstrap `java.util.ListIterator` for
  ArrayList/Vector/LinkedList (both traversal directions, indexes,
  `add`/`set`/`remove` through `listIterator()`/`listIterator(int)`,
  unmodifiable/synchronized wrapper delegation),
  and interface-aware
  `check-cast`/`instance-of` (`Map$Entry`, `List`, `CharSequence`, …),
  overlays for local `android.os.Binder` (Java transact machinery runs
  unmodified), and the `String(String)` copy ctor — enough to execute
  real `Binder` local transactions, `Message` pooling, `Intent`
  extras/parcel round-trips and `Uri.parse` from the framework dex,
  bootstrap `java.lang.ThreadLocal`, which unlocks the real
  `Looper.prepare`/`loop`, `MessageQueue` and `Handler`
  send/dispatch (2.0 queues are pure Java over `wait`/`notify`; an
  idle loop spins to the step limit in this single-threaded model),
   bootstrap `java.io.StringWriter`/`java.io.PrintWriter` (plus
   `Throwable.printStackTrace(PrintWriter)` writing the header line only)
   and bootstrap `java.io.CharArrayReader`/`java.io.CharArrayWriter`
   (UTF-16 unit storage, window constructor, mark/reset returning to the
   ctor offset, IOException after close on the reader; no-op close on
   the writer per Harmony),
   bootstrap `java.lang.String` Java 11+ methods `repeat`/`isBlank`/
   `strip`/`stripLeading`/`stripTrailing` (Unicode-whitespace-aware via
   a `Character.isWhitespace`-like predicate that excludes the
   non-breaking spaces; `repeat(-1)` throws `IllegalArgumentException`)
   and Java 15 `translateEscapes` (standard escapes, `\uXXXX`, octal
   `\0`-`\777`; malformed escapes left literal),
   bootstrap `java.io.PushbackInputStream`/`java.io.PushbackReader`
   (inner stream drained up front, capacity-limited pushback with
   `IOException` on overflow, `reset()` unsupported → `IOException`;
   `skip` asymmetry preserved: the reader throws
   `IllegalArgumentException` on negative counts, the stream returns 0)
   plus a fix for single-char `read()I` dispatch in
   `StringReader`/`InputStreamReader`/`BufferedReader` (the signature
   was compared against `"()"` instead of `"()I"`, so single-char reads
   always fell into the array-read branch and failed),
  and bootstrap `android.util.Pair`, so the real `android.text.TextUtils`
  helpers beyond `isEmpty`/`join`/`equals` (`indexOf` char forms, `split`,
  `htmlEncode` including its API-5 backslash bug, `isDigitsOnly`,
  `writeToParcel`), the real `android.util.Log` wrappers (including the
  `Throwable` overloads via `getStackTraceString`), and the real
  `android.os.Build`/`android.os.Environment` statics execute unmodified,
  and `Math.round` float/double, and catchable
  VM-raised exceptions (exact type, supertype, catch-all, uncaught,
  native-raised, and cross-frame propagation — the last against a
  minimal DEX built in-memory by the test)
   (`cargo test --workspace`: 297 tests).
- [x] `android2-binder`: Binder wire protocol (BC_TRANSACTION/BR_REPLY/BR_ERROR),
  flat binder object marshalling in Parcel, an in-process BinderDriver that
  routes transactions to exported local binder handles, and a ServiceManager
  (add_service/check_service/list_service) — 19 tests
  (`cargo test -p android2-binder`). **VM integration**: `android.os.Binder.transact`
  is now wired to `Vm.binder_driver`, so DEX code can `transact` to locally
  exported binder objects. (`cargo test -p android2-vm --test binder`: 2 integration tests.)
- [x] `ServiceManager` (service discovery): `android.os.ServiceManager`
  (`getService`/`checkService`/`addService`/`listService`) integrated with the
  VM binder driver — end-to-end `getService` → `transact` through service
  handle works. (`cargo test -p android2-vm --test servicemanager`: 3 integration tests.)
- [x] `Zygote` (app_process startup): `com.android.internal.os.ZygoteInit`
  (`main`, `preload`, `runSelectLoop`, `registerZygoteSocket`) registered as
  VM natives — phase-1 stubs that log and return, enabling DEX code to call
  ZygoteInit methods without `NoSuchMethod` errors. (`cargo test -p android2-vm --test zygote`: 3 integration tests.)
- [x] `java.lang.ThreadGroup`: `getParent`/`getName`/`activeCount`/`enumerate`/`destroy`/`isDestroyed`
  registered as VM natives — phase-1 stubs for app_process thread management.
  (`cargo test -p android2-vm --test threadgroup`: 5 integration tests.)
- [x] `java.util.ArrayDeque`: `addFirst`/`addLast`/`offerFirst`/`offerLast`/`getFirst`/`getLast`/
  `removeFirst`/`removeLast`/`peekFirst`/`peekLast`/`pollFirst`/`pollLast`/`push`/`pop`/`element`/
  `size`/`isEmpty`/`clear`/`contains` registered as VM natives — elements stored in a RustVec via
  `al_elems_mut`, following the same pattern as LinkedList.
  (`cargo test -p android2-vm --test arraydeque`: 5 integration tests.)
- [x] `java.io.File`: `exists`/`isFile`/`isDirectory`/`canRead`/`canWrite`/`canExecute`/`length`/`lastModified`/`delete`/`mkdir`/`mkdirs`/`list`/`listFiles`/`renameTo`/`getCanonicalPath`/`deleteOnExit`/`setWritable`/`setReadable`/`setExecutable`/`getFreeSpace`/`getTotalSpace`/`getUsableSpace`/`createNewFile`/`setLastModified`/`isHidden`/`setReadOnly`/`isAbsolute`/`compareTo`/`hashCode`/`equals`/`getPath`/`getName`/`getParent`/`getParentFile`/`getAbsolutePath`/`toString` plus static `listRoots()` returning `["/"].
- [x] `android2-init` CLI (`crates/init/cli`, standalone crate): `--rc`/`--root`/`--timeout` runner that executes the `early-boot`/`init`/`boot`/`late-init` trigger sequence, fires `on property:key=value` / `on property:key` actions from `setprop`, spawns services, waits for them and reports exit status; host e2e tests (7) cover a real service child, trigger ordering, a property trigger fired from boot, a missing `boot` trigger, class-based startup and nonzero exits. It is not a workspace member because linking an ARM binary still needs the cross C toolchain.
- [x] `android2-init` library (`crates/init`): parses the real AOSP 2.0
  `init.rc` and executes it against an isolated root. `mount` now calls
  `mount(2)` on Linux (fs type, device, target, `ro/nosuid/nodev/noexec/noatime/remount/bind/recursive`
  flags plus comma-joined data; failures return `ExecError::Io`), and `chown`
  resolves numeric or named users/groups (`getpwnam`/`getgrnam`, `-1` = no
  change) and calls `chown(2)`. Non-Linux hosts report mount as unsupported;
  unknown users/groups and missing paths are errors. (`cargo test -p android2-init`: 35 tests, including 5 privileged execution tests.)
- [x] `android2-framework` (Phase 6): the 18 SystemServer services (`ActivityManagerService`, `PackageManagerService`, `WindowManagerService`, `PowerManagerService`, `TelephonyManagerService`, `LocationManagerService`, `AlarmManagerService`, `BluetoothManagerService`, `SensorService`, `VibratorService`, `StatusBarService`, `InputManagerService`, `DropBoxManagerService`, `CommonTimeManagementService`, `MountService`, `NetworkManagementService`, `UsbService`, `CameraService`), all stateful (`&mut self` Binder handlers; `AlarmManagerService` upserts and cancels pending alarms by u32 ID and answers `GET_PENDING`) and registered by `SystemServer` — 21 tests.
- [x] `java.util.Optional`: `of`/`ofNullable`/`empty` statics, `get`
  (throws `NoSuchElementException` when empty), `isPresent`/`isEmpty`,
  `orElse`, `equals`/`hashCode`/`toString` — 5 tests in
  `crates/vm/tests/optional.rs`.
- [x] VM phase 3 rest: libcore boot classes complete (smoke test in `crates/vm/tests/libcore_boot.rs`).
  **Invoke dispatch verified**: `invoke-super` calls the superclass
  implementation (not the override), while `invoke-virtual`/`invoke-interface`
  dispatch to the receiver's override — covered by
  `crates/vm/tests/invoke_super.rs` (2 tests). **Per-thread VM state**: `ThreadContext`
  (frame_roots as GC roots, pending exception, move-result values) is now
  keyed by thread id in `Vm.thread_contexts`, so `Thread.start()` spawns a
  real Rust thread with its own register-frame stack. `Monitor.wait()` now
  blocks on a condvar (required by Looper/MessageQueue). Still pending:
  truly shared heap across threads (threads currently clone the VM via
  `Arc<Mutex<Vm>>` so only one runs at a time). `android.text.TextUtils`
  added with `isEmpty`/`join` natives (test in
  `crates/vm/tests/text_utils.rs`); more `android.text`/`android.util`
  classes with real constructors and formatting paths remain.
- [ ] Everything else.
