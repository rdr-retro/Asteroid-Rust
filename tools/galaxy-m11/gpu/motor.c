// Motor de dibujo con la GPU. Lee órdenes por la entrada (`orden.h`), dibuja
// con OpenGL ES 3 y, en el M11, las enseña sin que la CPU copie un píxel.
// En el PC (sin __ANDROID__) solo dibuja y devuelve la imagen: para pruebas.
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <GLES2/gl2ext.h>
#include "orden.h"

#define BUFFERS 3
static int W, H, salida_fd;
static double us(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e6 + t.tv_nsec / 1e3; }
static void fin(const char *que) { fprintf(stderr, "motor: %s\n", que); _exit(1); }

#define FUNCIONES(F) F(glActiveTexture) F(glAttachShader) F(glBindBuffer) F(glBindFramebuffer) F(glBindTexture) F(glBindVertexArray) F(glBlendFunc) \
    F(glBlitFramebuffer) F(glBufferData) F(glCheckFramebufferStatus) F(glClear) F(glClearColor) F(glCompileShader) F(glCreateProgram) F(glCreateShader) \
    F(glDeleteTextures) F(glDisable) F(glDrawArraysInstanced) F(glEnable) F(glEnableVertexAttribArray) F(glFinish) F(glFlush) F(glFramebufferTexture2D) F(glGenBuffers) \
    F(glGenFramebuffers) F(glGenTextures) F(glGenVertexArrays) F(glGetError) F(glGetProgramiv) F(glGetShaderInfoLog) F(glGetString) F(glGetUniformLocation) \
    F(glLinkProgram) F(glPixelStorei) F(glReadPixels) F(glShaderSource) F(glTexImage2D) F(glTexParameteri) F(glUniform1i) F(glUniform2f) F(glUseProgram) \
    F(glVertexAttribDivisor) F(glVertexAttribIPointer) F(glVertexAttribPointer) F(glViewport)
#define DECLARA(n) static __typeof__(&n) p_##n;
FUNCIONES(DECLARA)
#define CARGA(n) if (!(p_##n = (__typeof__(&n))dlsym(gl, #n))) fin("falta " #n);

// Un programa por clase de orden: en esta GPU, uno que sirva para todo tarda
// diez veces más. El caro (formas) solo se usa donde hay curvas.
enum { P_COLOR, P_IMAGEN, P_MASCARA, P_FORMA, PROGRAMAS };
#define CABEZA "#version 300 es\nprecision highp float; precision highp int;\n" \
"layout(location=0) in uvec4 a; layout(location=1) in vec4 dst; layout(location=2) in vec4 clip; layout(location=3) in vec4 src;" \
"layout(location=4) in vec4 dato; layout(location=5) in vec4 red; layout(location=6) in vec4 radio; uniform vec2 pantalla;" \
"vec2 punto(){ vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); vec4 v=vec4(max(dst.xy,clip.xy),min(dst.zw,clip.zw));" \
" vec2 p=mix(v.xy,max(v.xy,v.zw),q); gl_Position=vec4(p/pantalla*2.-1.,0,1); return p; }" \
"vec4 tinta(){ return vec4(float(a.z>>16&255u),float(a.z>>8&255u),float(a.z&255u),float(a.z>>24))/255.; }"
static const char *FUENTES[PROGRAMAS][2] = {
    { CABEZA "flat out mediump vec4 c; void main(){ punto(); vec4 t=tinta(); c=vec4(t.rgb*t.a,t.a); }",
      "#version 300 es\nprecision mediump float; flat in vec4 c; out vec4 o; void main(){ o=c; }" },
    { CABEZA "uniform sampler2D t; out highp vec2 u; flat out mediump float k; void main(){ vec2 p=punto(); k=dato.z; u=(src.xy+(p-dst.xy)*(src.zw-src.xy)/(dst.zw-dst.xy))/vec2(textureSize(t,0)); }",
      "#version 300 es\nprecision mediump float; uniform sampler2D t; in highp vec2 u; flat in float k; out vec4 o; void main(){ vec4 c=texture(t,u); float a=c.a*k; o=vec4(c.bgr*a,a); }" },
    { CABEZA "uniform sampler2D t; out highp vec2 u; flat out mediump vec4 c; void main(){ vec2 p=punto(); vec4 i=tinta(); c=vec4(i.rgb*i.a,i.a); u=(src.xy+(p-dst.xy)*(src.zw-src.xy)/(dst.zw-dst.xy))/vec2(textureSize(t,0)); }",
      "#version 300 es\nprecision mediump float; uniform sampler2D t; in highp vec2 u; flat in vec4 c; out vec4 o; void main(){ o=c*texture(t,u).r; }" },
    { CABEZA "flat out uint tipo; flat out vec4 color; flat out vec4 s, d, r, m; flat out float rr; out vec2 p; void main(){ p=punto(); tipo=a.x; color=tinta(); s=src; d=dato; m=dst; r=red; rr=radio.x; }",
      "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D;"
      "flat in uint tipo; flat in vec4 color; flat in vec4 s, d, r, m; flat in float rr; in vec2 p; uniform sampler2D t; out vec4 o;"
      "float caja(vec2 p, vec4 b, float rad){ vec2 q=abs(p-(b.xy+b.zw)*.5)-(b.zw-b.xy)*.5+rad; return min(max(q.x,q.y),0.)+length(max(q,0.))-rad; }"
      "vec2 donde(){ return (s.xy+(p-m.xy)*(s.zw-s.xy)/(m.zw-m.xy))/vec2(textureSize(t,0)); }"
      "void main(){"
      " float a=1.; vec4 c=color;"
      " if(tipo==1u){ c=texture(t,donde()).bgra; a=d.z; }"
      " else if(tipo==2u) a=texture(t,donde()).r;"
      " else if(tipo==3u) a=clamp(.5-caja(p,s,d.x),0.,1.);"
      " else if(tipo==4u){ float k=clamp(.5-caja(p,s,d.x)/(2.*d.y),0.,1.); a=k*k*(3.-2.*k); }"
      " else if(tipo==5u) a=clamp(d.y*.5+.5-abs(length(p-s.xy)-d.x),0.,1.);"
      " else if(tipo==6u){ vec2 e=s.zw-s.xy; float k=clamp(dot(p-s.xy,e)/max(dot(e,e),1e-6),0.,1.); a=clamp(d.y*.5+.5-length(p-s.xy-e*k),0.,1.); }"
      " if(rr>0.) a*=clamp(.5-caja(p,r,rr),0.,1.);"
      " a*=c.a; o=vec4(c.rgb*a,a); }" },
};
static GLuint programa[PROGRAMAS];

struct tex { uint32_t id; GLuint gl; int w, h; };
static struct tex *tabla; static uint32_t cabida, usadas;
static struct tex *busca(uint32_t id) {
    if (!cabida) return NULL;
    for (uint32_t i = id * 2654435761u & (cabida - 1);; i = (i + 1) & (cabida - 1)) {
        if (tabla[i].id == id) return &tabla[i];
        if (!tabla[i].id) return NULL;
    }
}
static struct tex *mete(uint32_t id) {
    struct tex *e = busca(id); if (e) return e;
    if (usadas * 2 >= cabida) {
        struct tex *v = tabla; uint32_t n = cabida; cabida = n ? n * 2 : 1024; tabla = calloc(cabida, sizeof *tabla); usadas = 0;
        if (!tabla) fin("sin memoria");
        for (uint32_t i = 0; i < n; i++) if (v[i].id && v[i].gl) *mete(v[i].id) = v[i];
        free(v);
    }
    uint32_t i = id * 2654435761u & (cabida - 1); while (tabla[i].id) i = (i + 1) & (cabida - 1);
    tabla[i].id = id; usadas++; return &tabla[i];
}

static int lee(void *a, size_t n) {
    for (size_t k = 0; k < n;) { ssize_t r = read(0, (char *)a + k, n - k); if (r > 0) k += r; else if (r == 0 || errno != EINTR) return 0; }
    return 1;
}
static void manda(uint32_t tipo, const void *a, uint32_t n) {
    uint32_t c[2] = { tipo, n };
    for (int v = 0; v < 2; v++) {
        const char *b = v ? a : (void *)c; size_t t = v ? n : sizeof c;
        while (t) { ssize_t r = write(salida_fd, b, t); if (r > 0) { b += r; t -= r; } else if (errno != EINTR) _exit(0); }
    }
}

static GLuint lienzo[BUFFERS], tex_lienzo[BUFFERS]; static int turno, ultimo = -1;
static void crea_textura(GLuint t, int filtro) {
    p_glBindTexture(GL_TEXTURE_2D, t);
    p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, filtro); p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, filtro);
    p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE); p_glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
}

#ifdef __ANDROID__
#include "panel.h"
#else
static void abre_panel(void) {
    for (int i = 0; i < BUFFERS; i++) { crea_textura(tex_lienzo[i], GL_LINEAR); p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0); }
}
static int ensena(int i) { return 0; }
static void *egl_pantalla(void *egl) {
    EGLDisplay (*f)(EGLenum, void *, const EGLAttrib *) = dlsym(egl, "eglGetPlatformDisplay");
    return f ? f(0x31DD /* sin pantalla */, EGL_DEFAULT_DISPLAY, NULL) : EGL_NO_DISPLAY;
}
#endif

static struct orden *lista; static uint32_t cuantas, sitio;
static void anade(const struct orden *o) {
    if (cuantas == sitio) { sitio = sitio ? sitio * 2 : 1024; if (!(lista = realloc(lista, sitio * sizeof *lista))) fin("sin memoria"); }
    lista[cuantas++] = *o;
}
static void trozo(struct orden o, float x0, float y0, float x1, float y1) {
    if (x0 > o.recorte[0]) o.recorte[0] = x0;
    if (y0 > o.recorte[1]) o.recorte[1] = y0;
    if (x1 < o.recorte[2]) o.recorte[2] = x1;
    if (y1 < o.recorte[3]) o.recorte[3] = y1;
    if (o.recorte[0] < o.recorte[2] && o.recorte[1] < o.recorte[3]) anade(&o);
}
/// Lo de dentro de `r` (enteros) va liso; el resto, en cuatro franjas.
static void parte(const struct orden *o, struct orden liso, float x0, float y0, float x1, float y1) {
    const float N = 1e6f;
    if (x1 - x0 < 8 || y1 - y0 < 8) { anade(o); return; }
    trozo(*o, -N, -N, N, y0); trozo(*o, -N, y1, N, N); trozo(*o, -N, y0, x0, y1); trozo(*o, x1, y0, N, y1);
    trozo(liso, x0, y0, x1, y1);
}
static float arriba(float v) { int i = v; return i < v ? i + 1 : i; }
static float abajo(float v) { int i = v; return i > v ? i - 1 : i; }
static void reparte(const struct orden *o) {
    struct orden l = *o; l.tipo = COLOR;
    if (o->radio[0] > 0) {
        // Dentro del recorte con esquinas, lejos de ellas, no hay nada que recortar.
        const float *r = o->redondo; float q = o->radio[0];
        if (o->tipo > MASCARA) { anade(o); return; }
        l = *o; l.radio[0] = 0;
        float x0 = arriba(r[0] + .5f), y0 = arriba(r[1] + q + .5f), x1 = abajo(r[2] - .5f), y1 = abajo(r[3] - q - .5f);
        if (r[0] == (int)r[0] && r[2] == (int)r[2]) { x0 = r[0]; x1 = r[2]; }
        parte(o, l, x0, y0, x1, y1);
    } else if (o->tipo == REDONDO) {
        const float *r = o->origen; float q = o->dato[0];
        float x0 = arriba(r[0] + .5f), x1 = abajo(r[2] - .5f);
        if (r[0] == (int)r[0] && r[2] == (int)r[2]) { x0 = r[0]; x1 = r[2]; }
        parte(o, l, x0, arriba(r[1] + q + .5f), x1, abajo(r[3] - q - .5f));
    } else if (o->tipo == SOMBRA) {
        const float *r = o->origen; float q = o->dato[1], w = o->dato[0] > q ? o->dato[0] : q;
        parte(o, l, arriba(r[0] + q), arriba(r[1] + w), abajo(r[2] - q), abajo(r[3] - w));
    } else anade(o);
}

static void dibuja(const struct orden *o, uint32_t n) {
    cuantas = 0; for (uint32_t i = 0; i < n; i++) reparte(&o[i]);
    o = lista; n = cuantas;
    p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[turno]); p_glViewport(0, 0, W, H);
    p_glClearColor(0, 0, 0, 1); p_glClear(GL_COLOR_BUFFER_BIT);
    p_glBufferData(GL_ARRAY_BUFFER, n * sizeof *o, o, GL_STREAM_DRAW);
    GLuint puesta = 0; int prog = -1, mezcla = -1;
    for (uint32_t i = 0; i < n;) {
        // Seguidas mientras no cambie el programa ni la textura.
        int usa = o[i].radio[0] > 0 ? P_FORMA : o[i].tipo <= MASCARA ? (int)o[i].tipo : P_FORMA;
        int tapa = usa == P_IMAGEN && o[i].opaca && o[i].dato[2] >= 1; GLuint quiere = 0; uint32_t j = i;
        for (; j < n; j++) {
            int otro = o[j].radio[0] > 0 ? P_FORMA : o[j].tipo <= MASCARA ? (int)o[j].tipo : P_FORMA;
            if (otro != usa || (usa == P_IMAGEN && o[j].opaca && o[j].dato[2] >= 1) != tapa) break;
            if (o[j].tipo != IMAGEN && o[j].tipo != MASCARA) continue;
            struct tex *e = busca(o[j].textura); GLuint g = e ? e->gl : 0;
            if (quiere && g != quiere) break;
            quiere = g;
        }
        if (usa != prog) p_glUseProgram(programa[prog = usa]);
        if (tapa == mezcla || mezcla < 0) { if ((mezcla = !tapa)) p_glEnable(GL_BLEND); else p_glDisable(GL_BLEND); }
        if (quiere && quiere != puesta) { p_glBindTexture(GL_TEXTURE_2D, quiere); puesta = quiere; }
        for (int k = 0; k < 7; k++) {
            const void *d = (void *)(uintptr_t)(i * sizeof *o + k * 16);
            if (k) p_glVertexAttribPointer(k, 4, GL_FLOAT, GL_FALSE, sizeof *o, d); else p_glVertexAttribIPointer(0, 4, GL_UNSIGNED_INT, sizeof *o, d);
        }
        p_glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, j - i);
        i = j;
    }
}

#ifdef DEMO
#include "demo.h"
#endif

int main(int argc, char **argv) {
    if (argc < 3 || (W = atoi(argv[1])) <= 0 || (H = atoi(argv[2])) <= 0) fin("uso: motor ANCHO ALTO");
#ifdef DEMO
    int cano[2]; pipe(cano); if (!fork()) demo(cano[1]);
    dup2(cano[0], 0); close(cano[1]);
    double t_gpu = 0, t_ini = 0, t_ant = 0, peor = 0; int cuantos = 0, lentos = 0;
#endif
    // Los controladores escriben por la salida: las respuestas van por su lado.
#ifdef DEMO
    salida_fd = open("/dev/null", O_WRONLY);
#else
    salida_fd = dup(1); dup2(2, 1);
#endif
#ifdef __ANDROID__
    void *egl = dlopen("libEGL_adreno.so", RTLD_NOW | RTLD_GLOBAL), *gl = dlopen("libGLESv2_adreno.so", RTLD_NOW | RTLD_GLOBAL);
#else
    void *egl = dlopen("libEGL.so.1", RTLD_NOW | RTLD_GLOBAL), *gl = dlopen("libGLESv2.so.2", RTLD_NOW | RTLD_GLOBAL);
#endif
    if (!egl || !gl) fin(dlerror());
#define E(n) __typeof__(&n) p_##n = (__typeof__(&n))dlsym(egl, #n); if (!p_##n) fin("falta " #n);
    E(eglGetDisplay) E(eglInitialize) E(eglChooseConfig) E(eglCreateContext) E(eglMakeCurrent) E(eglBindAPI)
    FUNCIONES(CARGA)
#ifdef __ANDROID__
    EGLDisplay d = p_eglGetDisplay(EGL_DEFAULT_DISPLAY);
#else
    EGLDisplay d = egl_pantalla(egl);
#endif
    if (!p_eglInitialize(d, 0, 0)) fin("eglInitialize");
    p_eglBindAPI(EGL_OPENGL_ES_API);
    EGLint ca[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR, EGL_SURFACE_TYPE, EGL_PBUFFER_BIT, EGL_ALPHA_SIZE, 8, EGL_NONE }, n = 0, xa[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    EGLConfig c; if (!p_eglChooseConfig(d, ca, &c, 1, &n) || !n) fin("eglChooseConfig");
    EGLContext x = p_eglCreateContext(d, c, 0, xa); if (!x || !p_eglMakeCurrent(d, 0, 0, x)) fin("sin contexto");
    fprintf(stderr, "motor: %s\n", p_glGetString(GL_RENDERER));

    for (int q = 0; q < PROGRAMAS; q++) {
        GLuint prog = programa[q] = p_glCreateProgram(); GLint ok = 0; char log[1024];
        for (int i = 0; i < 2; i++) {
            GLuint s = p_glCreateShader(i ? GL_FRAGMENT_SHADER : GL_VERTEX_SHADER); *log = 0;
            p_glShaderSource(s, 1, &FUENTES[q][i], 0); p_glCompileShader(s); p_glGetShaderInfoLog(s, sizeof log, 0, log);
            if (*log) fprintf(stderr, "motor: programa %d: %s\n", q, log);
            p_glAttachShader(prog, s);
        }
        p_glLinkProgram(prog); p_glGetProgramiv(prog, GL_LINK_STATUS, &ok); if (!ok) fin("un programa no enlaza");
        p_glUseProgram(prog); p_glUniform2f(p_glGetUniformLocation(prog, "pantalla"), W, H); p_glUniform1i(p_glGetUniformLocation(prog, "t"), 0);
    }
    GLuint va, vb; p_glGenVertexArrays(1, &va); p_glBindVertexArray(va); p_glGenBuffers(1, &vb); p_glBindBuffer(GL_ARRAY_BUFFER, vb);
    for (int k = 0; k < 7; k++) { p_glEnableVertexAttribArray(k); p_glVertexAttribDivisor(k, 1); }
    p_glEnable(GL_BLEND); p_glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA); p_glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    p_glGenTextures(BUFFERS, tex_lienzo); p_glGenFramebuffers(BUFFERS, lienzo);
#ifdef __ANDROID__
    abre_panel(d, egl);
#else
    abre_panel();
#endif
    for (int i = 0; i < BUFFERS; i++) {
        p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[i]); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex_lienzo[i], 0);
        if (p_glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) fin("lienzo incompleto");
    }
    // Copia del último fotograma, para las transiciones.
    GLuint copia, fcopia; p_glGenTextures(1, &copia); p_glGenFramebuffers(1, &fcopia); crea_textura(copia, GL_LINEAR);
    p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0);
    p_glBindFramebuffer(GL_FRAMEBUFFER, fcopia); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, copia, 0);
    *mete(ANTERIOR) = (struct tex){ ANTERIOR, copia, W, H };
    manda(R_LISTO, 0, 0);

    uint32_t m[2]; char *b = NULL; size_t hay = 0;
    while (lee(m, sizeof m)) {
        if (m[1] > hay) { free(b); hay = m[1]; if (hay > 64u << 20 || !(b = malloc(hay))) fin("mensaje demasiado grande"); }
        if (m[1] && !lee(b, m[1])) break;
        uint32_t *u = (uint32_t *)b;
        if (m[0] == M_TEXTURA && m[1] >= 16) {
            size_t pide = (size_t)u[1] * u[2] * (u[3] ? 1 : 4); if (u[1] > 8192 || u[2] > 8192 || pide != m[1] - 16) fin("textura mal formada");
            struct tex *e = mete(u[0]); if (!e->gl) p_glGenTextures(1, &e->gl);
            crea_textura(e->gl, GL_LINEAR); e->w = u[1]; e->h = u[2];
            if (u[3]) p_glTexImage2D(GL_TEXTURE_2D, 0, GL_R8, e->w, e->h, 0, GL_RED, GL_UNSIGNED_BYTE, b + 16);
            else p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, e->w, e->h, 0, GL_RGBA, GL_UNSIGNED_BYTE, b + 16);
        } else if (m[0] == M_BORRA && m[1] == 4) {
            struct tex *e = busca(u[0]); if (e && e->gl) { p_glDeleteTextures(1, &e->gl); e->gl = 0; }
        } else if (m[0] == M_CUADRO && m[1] >= 8 && m[1] == 8 + u[1] * sizeof(struct orden)) {
            double a = us(); dibuja((struct orden *)(b + 8), u[1]); p_glFinish(); double g = us();
            int mal = ensena(turno); ultimo = turno; turno = (turno + 1) % BUFFERS;
            uint32_t r[4] = { u[0], g - a, us() - a, mal }; manda(R_CUADRO, r, sizeof r);
#ifdef DEMO
            double ya = us(); if (!cuantos) t_ini = ya; else { t_gpu += g - a; if (cuantos > 5) { if (ya - t_ant > peor) peor = ya - t_ant; lentos += ya - t_ant > 17500; } }
            t_ant = ya; cuantos++; if (mal) fprintf(stderr, "motor: panel %s\n", strerror(mal));
#endif
        } else if (m[0] == M_GUARDA && ultimo >= 0) {
            p_glBindFramebuffer(GL_READ_FRAMEBUFFER, lienzo[ultimo]); p_glBindFramebuffer(GL_DRAW_FRAMEBUFFER, fcopia);
            p_glBlitFramebuffer(0, 0, W, H, 0, 0, W, H, GL_COLOR_BUFFER_BIT, GL_NEAREST);
        } else if (m[0] == M_LEE) {
            char *z = calloc(W * H, 4); if (!z) fin("sin memoria");
            if (ultimo >= 0) { p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[ultimo]); p_glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, z); }
            manda(R_PIXELES, z, W * H * 4); free(z);
        } else if (m[0] != M_GUARDA) fin("orden desconocida");
    }
#ifdef DEMO
    fprintf(stderr, "motor: %d fotogramas, %.1f fps, GPU %.2f ms, peor %.1f ms, tarde %d\n", cuantos, (cuantos - 1) * 1e6 / (t_ant - t_ini), t_gpu / 1e3 / (cuantos - 1), peor / 1e3, lentos);
#endif
    _exit(0);
}
