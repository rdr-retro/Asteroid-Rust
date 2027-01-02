// VENTANA cuando la pantalla no lee lo que dibuja la GPU: el motor recoge cada
// imagen, la agranda al doble y la deja él mismo en la memoria del panel, en
// sus hilos, mientras la GPU ya dibuja la siguiente.
#pragma once
#include <linux/fb.h>
#include <semaphore.h>
#include <sys/mman.h>
#include <sys/resource.h>
static struct {
    int orden;  // 0 RGBA, como lo da la GPU; 1 BGRA
    int fd, w, h, paso, hojas, hoja, listo;  // w, h: del lienzo de pie; paso: palabras por fila
    uint32_t *mapa, *copia[2]; struct fb_var_screeninfo var;
    sem_t libres, llenas, mitad, hecha; int pone, quita;  // dos copias: una se enseña y otra se llena
    const uint32_t *de; uint32_t *a;
    GLuint recto, tex_recto;
    double t_dobla, t_panel; int n, fallos;
} dp;

static inline uint32_t dp_color(uint32_t p) { return dp.orden == 0 ? p : (p & 0xff00ff00u) | (p & 255) << 16 | (p >> 16 & 255); }
/// Filas `y0..y1` del lienzo, al doble de ancho y de alto.
static void dobla(uint32_t *a, int paso, const uint32_t *de, int w, int y0, int y1) {
    uint32_t fila[w * 2] __attribute__((aligned(64)));
    for (int y = y0; y < y1; y++) {
        const uint32_t *s = de + (size_t)y * w; uint32_t *d = a + (size_t)y * 2 * paso;
        int x = 0;
#ifdef __ARM_NEON
        for (; x + 8 <= w; x += 8) {
            uint32x4_t p = vld1q_u32(s + x), q = vld1q_u32(s + x + 4);
            if (dp.orden) {
                // El rojo y el azul cambian de sitio.
                p = vreinterpretq_u32_u8(vrev32q_u8(vreinterpretq_u8_u32(p))); q = vreinterpretq_u32_u8(vrev32q_u8(vreinterpretq_u8_u32(q)));
                p = vorrq_u32(vshrq_n_u32(p, 8), vshlq_n_u32(p, 24)); q = vorrq_u32(vshrq_n_u32(q, 8), vshlq_n_u32(q, 24));
            }
            uint32x4x2_t i = vzipq_u32(p, p), j = vzipq_u32(q, q);
            vst1q_u32(fila + x * 2, i.val[0]); vst1q_u32(fila + x * 2 + 4, i.val[1]); vst1q_u32(fila + x * 2 + 8, j.val[0]); vst1q_u32(fila + x * 2 + 12, j.val[1]);
        }
#endif
        for (; x < w; x++) fila[x * 2] = fila[x * 2 + 1] = dp_color(s[x]);
        // La memoria del panel es lenta de leer: las dos filas salen de aquí.
        memcpy(d, fila, w * 8); memcpy(d + paso, fila, w * 8);
    }
}
static void *dp_ayuda(void *nada) {
    (void)nada; setpriority(PRIO_PROCESS, 0, -8);
    for (;;) { while (sem_wait(&dp.mitad)) {} dobla(dp.a, dp.paso, dp.de, dp.w, dp.h / 2, dp.h); sem_post(&dp.hecha); }
}
static void *dp_hilo(void *nada) {
    (void)nada; setpriority(PRIO_PROCESS, 0, -8);
    for (;;) {
        while (sem_wait(&dp.llenas)) {}
        double t = us(); int hoja = (dp.hoja + 1) % dp.hojas;
        dp.de = dp.copia[dp.quita]; dp.a = dp.mapa + (size_t)hoja * dp.h * 2 * dp.paso;
        sem_post(&dp.mitad); dobla(dp.a, dp.paso, dp.de, dp.w, 0, dp.h / 2); while (sem_wait(&dp.hecha)) {}
        dp.quita ^= 1; sem_post(&dp.libres);
        double d = us(); dp.var.yoffset = hoja * dp.h * 2;
        // Vuelve cuando el panel ya la ha cogido. Apagado se niega: no pasa nada.
        if (ioctl(dp.fd, FBIOPAN_DISPLAY, &dp.var)) { if (!dp.fallos++) fprintf(stderr, "motor: el panel no cambia de hoja: %s\n", strerror(errno)); } else { dp.hoja = hoja; dp.fallos = 0; }
        dp.t_dobla += d - t; dp.t_panel += us() - d;
        if (++dp.n == 300) { fprintf(stderr, "motor: agrandar %.1f ms, panel %.1f ms\n", dp.t_dobla / 3e5, dp.t_panel / 3e5); dp.n = 0; dp.t_dobla = dp.t_panel = 0; }
    }
}
/// Desde ahora enseña el motor. 0 si este panel no es como se espera.
static int dp_abre(void) {
    struct fb_fix_screeninfo fix; int w = giro ? H : W, h = giro ? W : H;
    if (dp.listo) return 1;
    if ((dp.fd = open("/dev/graphics/fb0", O_RDWR | O_CLOEXEC)) < 0 || ioctl(dp.fd, FBIOGET_VSCREENINFO, &dp.var) || ioctl(dp.fd, FBIOGET_FSCREENINFO, &fix)) { fprintf(stderr, "motor: fb0: %s\n", strerror(errno)); return 0; }
    int rojo = dp.var.red.offset, azul = dp.var.blue.offset;
    fprintf(stderr, "motor: panel de %ux%u (%ux%u), %u bits, rojo %d, azul %d, %u por fila, %u en total\n", dp.var.xres, dp.var.yres, dp.var.xres_virtual, dp.var.yres_virtual, dp.var.bits_per_pixel, rojo, azul, fix.line_length, fix.smem_len);
    // El gralloc de Qualcomm declara RGBA contando desde el otro extremo: rojo en 24.
    dp.orden = (rojo == 0 && azul == 16) || (rojo == 24 && azul == 8) ? 0 : rojo == 16 && azul == 0 ? 1 : -1;
    if (dp.var.bits_per_pixel != 32 || dp.orden < 0 || (int)dp.var.xres != w * 2 || (int)dp.var.yres != h * 2 || fix.line_length % 4) return 0;
    dp.w = w; dp.h = h; dp.paso = fix.line_length / 4; dp.hojas = fix.smem_len / (fix.line_length * dp.var.yres);
    if ((int)(dp.var.yres_virtual / dp.var.yres) < dp.hojas) dp.hojas = dp.var.yres_virtual / dp.var.yres;
    if (dp.hojas > 3) dp.hojas = 3;
    if (dp.hojas < 2) { fprintf(stderr, "motor: el panel solo tiene una hoja\n"); return 0; }
    dp.mapa = mmap(0, fix.smem_len, PROT_READ | PROT_WRITE, MAP_SHARED, dp.fd, 0); if (dp.mapa == MAP_FAILED) { fprintf(stderr, "motor: fb0 sin mapa: %s\n", strerror(errno)); return 0; }
    for (int i = 0; i < 2; i++) if (posix_memalign((void **)&dp.copia[i], 64, (size_t)w * h * 4)) return 0;
    dp.hoja = dp.var.yoffset / dp.var.yres;
    p_glGenFramebuffers(1, &dp.recto); p_glGenTextures(1, &dp.tex_recto); crea_textura(dp.tex_recto, GL_LINEAR);
    p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0);
    p_glBindFramebuffer(GL_FRAMEBUFFER, dp.recto); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, dp.tex_recto, 0);
    sem_init(&dp.libres, 0, 2); sem_init(&dp.llenas, 0, 0); sem_init(&dp.mitad, 0, 0); sem_init(&dp.hecha, 0, 0);
    pthread_t a, b; if (pthread_create(&a, 0, dp_hilo, 0) || pthread_create(&b, 0, dp_ayuda, 0)) fin("sin hilos de pantalla");
    fprintf(stderr, "motor: enseña él mismo, %d hojas\n", dp.hojas);
    return dp.listo = 1;
}
/// Recoge el lienzo `i` (espera a la GPU) y lo encola. Devuelve cuándo acabó la GPU.
static double dp_ensena(int i) {
    while (sem_wait(&dp.libres)) {}
    if (giro) {
        p_glBindFramebuffer(GL_FRAMEBUFFER, dp.recto); p_glViewport(0, 0, dp.w, dp.h); p_glDisable(GL_BLEND);
        p_glUseProgram(v_prog); p_glUniform1i(v_lado, giro + 8); p_glBindTexture(GL_TEXTURE_2D, tex_lienzo[i]);
        p_glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, 1); p_glEnable(GL_BLEND);
    } else p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[i]);
    p_glReadPixels(0, 0, dp.w, dp.h, GL_RGBA, GL_UNSIGNED_BYTE, dp.copia[dp.pone]); double t = us();
    dp.pone ^= 1; sem_post(&dp.llenas);
    return t;
}
