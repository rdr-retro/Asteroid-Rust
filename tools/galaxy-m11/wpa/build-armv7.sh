# wpa_supplicant 2.11 estático para el Galaxy S3 mini (ARMv7, núcleo 3.0): nl80211 y, de reserva, wext.
# Antes, descomprimir libnl y wpa_supplicant en $W; zcc7 es zig cc -target arm-linux-musleabihf -mcpu=cortex_a9.
set -e; S=${S:?carpeta con zcc7}; W=$S/wpa7; Z=~/.cache/wa/zig/ziglang/zig; cd $W; export TMPDIR=$S
(cd libnl-3.11.0 && CC=$S/zcc7 AR=$HOME/.cache/wa/zar RANLIB="$Z ranlib" CFLAGS="-Os -ffunction-sections -fdata-sections" PATH=$HOME/.cache/wa/rom/wpa/nada:$PATH ./configure --host=arm-linux-musleabihf --prefix=$W/out --enable-static --disable-shared --disable-cli --disable-debug > cfg.log 2>&1 && make -j6 lib/libnl-3.la lib/libnl-genl-3.la > make.log 2>&1)
mkdir -p out/lib out/include; cp libnl-3.11.0/lib/.libs/libnl-3.a libnl-3.11.0/lib/.libs/libnl-genl-3.a out/lib/; cp -r libnl-3.11.0/include out/include/libnl3
# HTC One M7: una familia de mensajes que libnl no entiende dejaba nl80211 sin arrancar.
P=${P:?ruta de familias-ajenas.patch}; (cd wpa_supplicant-2.11 && { patch -p1 -N --dry-run < "$P" >/dev/null && patch -p1 < "$P" || true; })
cd wpa_supplicant-2.11/wpa_supplicant
printf '%s\n' CONFIG_DRIVER_NL80211=y CONFIG_DRIVER_WEXT=y CONFIG_LIBNL32=y CONFIG_CTRL_IFACE=y CONFIG_BACKEND=file CONFIG_TLS=internal CONFIG_INTERNAL_LIBTOMMATH=y CONFIG_INTERNAL_LIBTOMMATH_FAST=y CONFIG_NO_CONFIG_BLOBS=y CONFIG_IEEE80211W=y CONFIG_IEEE80211R=y CONFIG_ELOOP=eloop CONFIG_L2_PACKET=linux > .config
make -j6 CC=$S/zcc7 EXTRA_CFLAGS="-Os -ffunction-sections -fdata-sections -I$W/out/include/libnl3" LDFLAGS="-static -Wl,--gc-sections -L$W/out/lib -s" LIBS="-L$W/out/lib -lnl-genl-3 -lnl-3 -lm -lpthread" V=1 wpa_supplicant > $W/wpa.log 2>&1
file wpa_supplicant; ls -l wpa_supplicant
