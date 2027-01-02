// Motor de dibujo con la GPU. Lee órdenes por la entrada (`orden.h`), dibuja
// con OpenGL ES 3 y, en el M11, las enseña sin que la CPU copie un píxel.
// En el PC (sin __ANDROID__) solo dibuja y devuelve la imagen: para pruebas.
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <pthread.h>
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
#ifdef __ARM_NEON
#include <arm_neon.h>
#endif
#include "orden.h"

// VENTANA: teléfonos de Android 4 y 5. La pantalla es la ventana del sistema y
// el lienzo, más pequeño, se agranda al enseñarlo. Sin cámara por la GPU.
#if defined(__ANDROID__) && !defined(VENTANA)
#define DIRECTO 1
#endif

#define BUFFERS 3
static int W, H, salida_fd;
static double us(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e6 + t.tv_nsec / 1e3; }
static void fin(const char *que) { fprintf(stderr, "motor: %s\n", que); _exit(1); }

#define FUNCIONES(F) F(glActiveTexture) F(glAttachShader) F(glBindBuffer) F(glBindFramebuffer) F(glBindTexture) F(glBindVertexArray) F(glBlendFunc) \
    F(glBufferData) F(glCheckFramebufferStatus) F(glClear) F(glClearColor) F(glCompileShader) F(glCreateProgram) F(glCreateShader) \
    F(glDeleteTextures) F(glDeleteFramebuffers) F(glDisable) F(glDrawArraysInstanced) F(glEnable) F(glEnableVertexAttribArray) F(glFinish) F(glFlush) F(glFramebufferTexture2D) F(glGenBuffers) \
    F(glGenFramebuffers) F(glGenTextures) F(glGenVertexArrays) F(glGetError) F(glGetProgramiv) F(glGetShaderInfoLog) F(glGetString) F(glGetUniformLocation) \
    F(glLinkProgram) F(glPixelStorei) F(glReadPixels) F(glShaderSource) F(glTexImage2D) F(glTexParameteri) F(glUniform1i) F(glUniform2f) F(glUseProgram) F(glDepthFunc) F(glDepthMask) F(glGenRenderbuffers) F(glBindRenderbuffer) F(glRenderbufferStorage) F(glFramebufferRenderbuffer) F(glDeleteRenderbuffers) \
    F(glVertexAttribDivisor) F(glVertexAttribIPointer) F(glVertexAttribPointer) F(glViewport)
#define DECLARA(n) static __typeof__(&n) p_##n;
FUNCIONES(DECLARA)
#define CARGA(n) if (!(p_##n = (__typeof__(&n))dlsym(gl, #n))) fin("falta " #n);

// Un programa por clase de orden: en esta GPU, uno que sirva para todo tarda
// diez veces más. El caro (formas) solo se usa donde hay curvas.
enum { P_COLOR, P_IMAGEN, P_MASCARA, P_FORMA, P_CAPA, P_CAMARA, P_TRIANGULO, PROGRAMAS };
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
    // Sin «flat»: en la Adreno 320 un entero plano congela lo que va con él (p).
    { CABEZA "out float clase; out vec4 color; out vec4 s, d, r, m; out float rr; out vec2 p; void main(){ p=punto(); clase=float(a.x); color=tinta(); s=src; d=dato; m=dst; r=red; rr=radio.x; }",
      "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D;"
      "in float clase; in vec4 color; in vec4 s, d, r, m; in float rr; in vec2 p; uniform sampler2D t; out vec4 o;"
      "float caja(vec2 p, vec4 b, float rad){ vec2 q=abs(p-(b.xy+b.zw)*.5)-(b.zw-b.xy)*.5+rad; return min(max(q.x,q.y),0.)+length(max(q,0.))-rad; }"
      "vec2 donde(){ return (s.xy+(p-m.xy)*(s.zw-s.xy)/(m.zw-m.xy))/vec2(textureSize(t,0)); }"
      "void main(){"
      " int tipo=int(clase+.5); float a=1.; vec4 c=color;"
      " if(tipo==1){ c=texture(t,donde()).bgra; a=d.z; }"
      " else if(tipo==2) a=texture(t,donde()).r;"
      " else if(tipo==3) a=clamp(.5-caja(p,s,d.x),0.,1.);"
      " else if(tipo==4){ float k=clamp(.5-caja(p,s,d.x)/(2.*d.y),0.,1.); a=k*k*(3.-2.*k); }"
      " else if(tipo==5) a=clamp(d.y*.5+.5-abs(length(p-s.xy)-d.x),0.,1.);"
      " else if(tipo==6){ vec2 e=s.zw-s.xy; float k=clamp(dot(p-s.xy,e)/max(dot(e,e),1e-6),0.,1.); a=clamp(d.y*.5+.5-length(p-s.xy-e*k),0.,1.); }"
      " else if(tipo==7){ c=texture(t,(mat2(s.xy,s.zw)*p+d.xy)/vec2(textureSize(t,0))); a=d.z; }"
      " if(rr>0.) a*=clamp(.5-caja(p,r,rr),0.,1.);"
      " if(tipo==7) o=c*a; else { a*=c.a; o=vec4(c.rgb*a,a); } }" },
    { CABEZA "uniform sampler2D t; out highp vec2 u; flat out mediump float k; void main(){ vec2 p=punto(); k=dato.z; u=(mat2(src.xy,src.zw)*p+dato.xy)/vec2(textureSize(t,0)); }",
      "#version 300 es\nprecision mediump float; uniform sampler2D t; in highp vec2 u; flat in float k; out vec4 o; void main(){ o=texture(t,u)*k; }" },
    // La matriz lleva de la esquina de `dst` a la imagen, de 0 a 1.
    { CABEZA "out highp vec2 u; flat out mediump float k; void main(){ vec2 p=punto(); k=dato.z; u=mat2(src.xy,src.zw)*(p-dst.xy)+dato.xy; }",
#ifdef DIRECTO
      "#version 300 es\n#extension GL_OES_EGL_image_external_essl3 : require\nprecision mediump float; uniform samplerExternalOES t; in highp vec2 u; flat in float k; out vec4 o; void main(){ o=vec4(texture(t,u).rgb*k,k); }" },
#else
      "#version 300 es\nprecision mediump float; in highp vec2 u; flat in float k; out vec4 o; void main(){ o=vec4(vec3(u,.5)*k,k); }" },
#endif
    // El vértice 3 de la tira repite el 2: no pinta nada. Sin nada `flat`: el
    // controlador del Adreno 320 junta `u` con un entero fijo y la deja fija.
    { CABEZA "uniform sampler2D t; out highp vec3 u; out mediump vec4 c; out highp vec4 r;"
      "void main(){ int i=min(gl_VertexID,2); vec3 p=i==0?src.xyz:i==1?vec3(src.w,dato.xy):vec3(dato.zw,red.x); vec2 q=i==0?red.yz:i==1?vec2(red.w,radio.y):radio.zw;"
      " float w=1./p.z; float z=i==0?dst.x:i==1?dst.y:dst.z; gl_Position=vec4((p.xy/pantalla*2.-1.)*w,(z*2.-1.)*w,w); u=vec3(q/vec2(textureSize(t,0)),float(a.w&7u)); c=tinta(); r=clip+vec4(.01,.01,-.01,-.01); }",
      "#version 300 es\nprecision mediump float; precision highp int; uniform sampler2D t; in highp vec3 u; in vec4 c; in highp vec4 r; out vec4 o;"
      "void main(){ int m=int(u.z+.5); highp vec2 p=gl_FragCoord.xy; if(p.x<r.x||p.y<r.y||p.x>=r.z||p.y>=r.w) discard;"
      " vec4 x=m>=4?vec4(1):texture(t,u.xy).bgra; int k=m>=4?m-4:m; if(k==1) o=x*c; else { float a=k==0?1.:x.a*c.a; o=vec4(x.rgb*c.rgb*a,a); } }" },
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

#ifdef DIRECTO
#include "panel.h"
#include "camara_gpu.h"
#else
static void camara_mira(void) {}
static void camara_devuelve(void) {}
#ifdef VENTANA
#include "ventana.h"
#endif
static void abre_panel(void) {
    for (int i = 0; i < BUFFERS; i++) { crea_textura(tex_lienzo[i], GL_LINEAR); p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0); }
}
#ifndef VENTANA
static int ensena(int i) { return 0; }
static void *egl_pantalla(void *egl) {
    EGLDisplay (*f)(EGLenum, void *, const EGLAttrib *) = dlsym(egl, "eglGetPlatformDisplay");
    return f ? f(0x31DD /* sin pantalla */, EGL_DEFAULT_DISPLAY, NULL) : EGL_NO_DISPLAY;
}
#endif
#endif

static GLuint vivo_textura(uint32_t id), tex_nada;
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

// Capas ya dibujadas, por clave. Se reaprovecha la que lleva más sin usarse.
#define CAPAS 24
static struct capa_hecha { uint64_t clave; GLuint tex, fb; uint32_t uso; } capas[CAPAS];
static uint32_t cuadro_n; static GLuint capa_tex[256]; static uint32_t pintadas;

static int clase(const struct orden *o) { return o->tipo == TRIANGULO ? P_TRIANGULO : o->tipo == CAMARA ? P_CAMARA : o->radio[0] > 0 ? P_FORMA : o->tipo <= MASCARA ? (int)o->tipo : o->tipo == CAPA || o->tipo == VIVO ? P_CAPA : o->tipo == CAMARA ? P_CAMARA : P_FORMA; }
static int tapa_todo(const struct orden *o, int usa) { return (usa == P_IMAGEN || usa == P_CAPA) && o->opaca && o->dato[2] >= 1; }

static void cruza(const float *a, const float *b, float *r) {
    for (int i = 0; i < 4; i++) r[i] = i < 2 ? (a[i] > b[i] ? a[i] : b[i]) : (a[i] < b[i] ? a[i] : b[i]);
}

/// Quita lo que va a quedar tapado del todo por algo opaco posterior.
static void destapa(void) {
    enum { TAPAS = 12 };
    float tapas[TAPAS][4]; int t = 0; uint32_t k = cuantas;
    for (uint32_t i = cuantas; i--;) {
        struct orden *o = &lista[i]; float r[4]; int oculta = 0;
        // Un triángulo no dice dónde cae, y uno con profundidad puede tapar a otro.
        if (o->tipo == TRIANGULO || (o->tipo == COLOR && o->opaca == 32)) { if (--k != i) lista[k] = *o; continue; }
        cruza(o->destino, o->recorte, r);
        for (int j = 0; j < t && !oculta; j++) oculta = r[0] >= tapas[j][0] && r[1] >= tapas[j][1] && r[2] <= tapas[j][2] && r[3] <= tapas[j][3];
        if (oculta || r[0] >= r[2] || r[1] >= r[3]) continue;
        int opaca = o->radio[0] <= 0 && ((o->tipo == COLOR && o->color >> 24 == 255) || (o->tipo == IMAGEN && o->opaca && o->dato[2] >= 1));
        if (opaca && (r[2] - r[0]) * (r[3] - r[1]) > 4096) {
            int j = t < TAPAS ? t++ : -1;
            // Dos franjas seguidas del mismo ancho tapan como una.
            for (int q = 0; q < t && q != j; q++) if (tapas[q][0] == r[0] && tapas[q][2] == r[2] && tapas[q][1] <= r[3] && tapas[q][3] >= r[1]) {
                if (r[1] < tapas[q][1]) tapas[q][1] = r[1];
                if (r[3] > tapas[q][3]) tapas[q][3] = r[3];
                if (j >= 0) t--;
                j = -1; break;
            }
            if (j >= 0) memcpy(tapas[j], r, sizeof r);
        }
        if (--k != i) lista[k] = *o;
    }
    cuantas -= k; memmove(lista, lista + k, cuantas * sizeof *lista);
}

// La profundidad, una para todos los lienzos: solo la pide OpenGL.
static GLuint hondo; static int hondo_w, hondo_h;
static void con_fondo(void) {
    if (!hondo || hondo_w != W || hondo_h != H) {
        if (hondo) p_glDeleteRenderbuffers(1, &hondo);
        p_glGenRenderbuffers(1, &hondo); p_glBindRenderbuffer(GL_RENDERBUFFER, hondo);
        p_glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT24, hondo_w = W, hondo_h = H);
    }
    p_glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, hondo);
}
static void borra_fondo(void) { p_glDepthMask(GL_TRUE); p_glClear(GL_DEPTH_BUFFER_BIT); }
/// Cómo mira la profundidad una orden: función y si la apunta; 0, no la mira.
static int mira(const struct orden *o) { return o->tipo == TRIANGULO && o->destino[3] > 0 ? (int)o->destino[3] << 1 | (o->opaca >> 3 & 1) : 0; }

static void dibuja(GLuint donde, const struct orden *o, uint32_t n, float fondo) {
    cuantas = 0; for (uint32_t i = 0; i < n; i++) reparte(&o[i]);
    destapa();
    o = lista; n = cuantas; pintadas += n;
    p_glBindFramebuffer(GL_FRAMEBUFFER, donde); p_glViewport(0, 0, W, H);
    p_glClearColor(0, 0, 0, fondo); p_glClear(GL_COLOR_BUFFER_BIT);
    if (!n) return;
    p_glBufferData(GL_ARRAY_BUFFER, n * sizeof *o, o, GL_STREAM_DRAW);
    GLuint puesta = 0; int prog = -1, mezcla = -1, hay = 0, visto = 0;
    for (uint32_t i = 0; i < n && !hay; i++) hay = mira(&o[i]);
    if (hay) { con_fondo(); borra_fondo(); }
    for (uint32_t i = 0; i < n;) {
        // Seguidas mientras no cambie el programa ni la textura.
        int usa = clase(&o[i]), tapa = tapa_todo(&o[i], usa), ve = mira(&o[i]); GLuint quiere = 0; uint32_t j = i;
        if (hay && o[i].tipo == COLOR && o[i].opaca == 32) { borra_fondo(); visto = -1; }
        for (; j < n; j++) {
            if (clase(&o[j]) != usa || tapa_todo(&o[j], usa) != tapa || mira(&o[j]) != ve || (j > i && o[j].tipo == COLOR && o[j].opaca == 32)) break;
            GLuint g = 0;
            if (o[j].tipo == CAPA) g = capa_tex[o[j].textura & 255];
            else if (o[j].tipo == VIVO) { if (!(g = vivo_textura(o[j].textura))) g = tex_nada; }
            else if (o[j].tipo == IMAGEN || o[j].tipo == MASCARA || (o[j].tipo == TRIANGULO && o[j].textura)) { struct tex *e = busca(o[j].textura); g = e ? e->gl : 0; }
            else continue;
            if (quiere && g != quiere) break;
            quiere = g;
        }
#ifdef DIRECTO
        // Sin imagen todavía se ve el fondo.
        if (usa == P_CAMARA) { GLuint t = camara_textura(); if (!t) { i = j; continue; } p_glBindTexture(GL_TEXTURE_EXTERNAL_OES, t); }
#endif
        if (ve != visto) { if ((visto = ve)) { p_glEnable(GL_DEPTH_TEST); p_glDepthFunc(ve >> 1); p_glDepthMask(ve & 1); } else p_glDisable(GL_DEPTH_TEST); }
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
    if (hay) { p_glDisable(GL_DEPTH_TEST); p_glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, 0); }
}

static int capa(uint64_t clave, uint32_t indice, const struct orden *o, uint32_t n) {
    struct capa_hecha *c = 0;
    for (int i = 0; i < CAPAS; i++) if (capas[i].tex && capas[i].clave == clave) { capas[i].uso = cuadro_n; capa_tex[indice] = capas[i].tex; return 1; }
    for (int i = 0; i < CAPAS; i++) if (!capas[i].tex) { c = &capas[i]; break; }
    // Antes que gastar más memoria, una que lleve tiempo sin salir.
    for (int i = 0; i < CAPAS; i++) if (capas[i].tex && cuadro_n - capas[i].uso > 30 && (!c || !c->tex || capas[i].uso < c->uso)) c = &capas[i];
    if (!c) for (int i = 0; i < CAPAS; i++) if (capas[i].uso != cuadro_n && (!c || capas[i].uso < c->uso)) c = &capas[i];
    if (!c) return 0;
    if (!c->tex) {
        p_glGenTextures(1, &c->tex); p_glGenFramebuffers(1, &c->fb); crea_textura(c->tex, GL_LINEAR);
        p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, W, H, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0);
        p_glBindFramebuffer(GL_FRAMEBUFFER, c->fb); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, c->tex, 0);
    }
    c->clave = clave; c->uso = cuadro_n; capa_tex[indice] = c->tex;
    dibuja(c->fb, o, n, 0);
    return 1;
}

/// Un mensaje M_CUADRO entero; 0 si está mal formado.
static int cuadro(const char *b, size_t n) {
    uint32_t k[2], u; if (n < 8) return 0;
    memcpy(k, b, 8); b += 8; n -= 8; cuadro_n++; pintadas = 0;
    if (k[1] > 256) return 0;
    for (uint32_t i = 0; i < k[1]; i++) {
        uint64_t clave; if (n < 12) return 0;
        memcpy(&clave, b, 8); memcpy(&u, b + 8, 4); b += 12; n -= 12;
        if (u > n / sizeof(struct orden) || !capa(clave, i, (const struct orden *)b, u)) return 0;
        b += u * sizeof(struct orden); n -= u * sizeof(struct orden);
    }
    if (n < 4) return 0;
    memcpy(&u, b, 4); b += 4; n -= 4;
    if (n != u * sizeof(struct orden)) return 0;
    dibuja(lienzo[turno], (const struct orden *)b, u, 1);
    return 1;
}

#ifdef VENTANA
#include "directo.h"
#endif
#include "gles.h"
// El envío a la pantalla va en su hilo: mientras espera al panel, la GPU ya
// dibuja el siguiente. Un lienzo se ve, otro espera y otro se dibuja.
static pthread_mutex_t cerrojo = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t aviso = PTHREAD_COND_INITIALIZER;
static int pendiente = -1, fallo;
__attribute__((unused)) static void *panel_hilo(void *nada) {
    (void)nada;
    pthread_mutex_lock(&cerrojo);
    for (;;) {
        while (pendiente < 0) pthread_cond_wait(&aviso, &cerrojo);
        int i = pendiente; pthread_mutex_unlock(&cerrojo);
        int mal = ensena(i);
        pthread_mutex_lock(&cerrojo); fallo = mal; pendiente = -1; pthread_cond_broadcast(&aviso);
    }
    return NULL;
}
/// Entrega un lienzo; espera a que el anterior haya llegado al panel.
__attribute__((unused)) static int entrega_lienzo(int i) {
    pthread_mutex_lock(&cerrojo);
    while (pendiente >= 0) pthread_cond_wait(&aviso, &cerrojo);
    pendiente = i; int mal = fallo; pthread_cond_broadcast(&aviso); pthread_mutex_unlock(&cerrojo);
    return mal;
}

#ifdef DEMO
#include "demo.h"
#endif
#ifdef CAIDA
#include "caida.h"
#endif

#ifdef VENTANA
#define ENTREGA ensena
#define TIPO EGL_WINDOW_BIT
#else
#define ENTREGA entrega_lienzo
#define TIPO EGL_PBUFFER_BIT
#endif

int main(int argc, char **argv) {
    if (argc < 3 || (W = atoi(argv[1])) <= 0 || (H = atoi(argv[2])) <= 0) fin("uso: motor ANCHO ALTO");
#ifdef DEMO
    int cano[2]; pipe(cano); if (!fork()) { if (argc > 3) demo_repite(cano[1], argv[3]); demo(cano[1]); }
    dup2(cano[0], 0); close(cano[1]);
    double t_gpu = 0, t_ini = 0, t_ant = 0, peor = 0; int cuantos = 0, lentos = 0;
#endif
#ifdef CAIDA
    int par[2]; socketpair(AF_UNIX, SOCK_SEQPACKET, 0, par);
    pid_t hija = fork(); if (!hija) { close(par[0]); c_camara(par[1], argc > 3 ? atoi(argv[3]) : 12); } close(par[1]);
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
#define CARGA_E(n) if (!(e_##n = (__typeof__(&n))dlsym(gl, #n))) fin("falta " #n);
    GLES_F(CARGA_E)
#ifdef __ANDROID__
    EGLDisplay d = p_eglGetDisplay(EGL_DEFAULT_DISPLAY);
#else
    EGLDisplay d = egl_pantalla(egl);
#endif
    if (!p_eglInitialize(d, 0, 0)) fin("eglInitialize");
    p_eglBindAPI(EGL_OPENGL_ES_API);
    EGLint ca[] = { EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT_KHR, EGL_SURFACE_TYPE, TIPO, EGL_ALPHA_SIZE, 8, EGL_NONE }, n = 0, xa[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    EGLConfig c; if (!p_eglChooseConfig(d, ca, &c, 1, &n) || !n) fin("eglChooseConfig");
    EGLContext x = p_eglCreateContext(d, c, 0, xa); if (!x) fin("sin contexto");
#ifdef VENTANA
    abre_ventana(egl, d, c, x);
#else
    if (!p_eglMakeCurrent(d, 0, 0, x)) fin("sin contexto");
#endif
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
#ifdef CAIDA
    _exit(caida(egl, d, par[0], hija));
#endif
#ifdef DIRECTO
    abre_panel(d, egl); camara_abre(egl, d);
#else
    abre_panel();
#endif
    for (int i = 0; i < BUFFERS; i++) {
        p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[i]); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, tex_lienzo[i], 0);
        if (p_glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) fin("lienzo incompleto");
    }
#ifdef VENTANA
    prepara_pantalla();
#else
    pthread_t hilo; if (pthread_create(&hilo, 0, panel_hilo, 0)) fin("sin hilo de pantalla");
#endif
    g_x = x; g_c = c; g_d = d; g_crea = (__typeof__(g_crea))dlsym(egl, "eglCreateContext"); g_usa = (__typeof__(g_usa))dlsym(egl, "eglMakeCurrent"); g_borra = (__typeof__(g_borra))dlsym(egl, "eglDestroyContext");
#ifdef VENTANA
    g_s = v_s;
#endif
    { uint32_t negro = 0; p_glGenTextures(1, &tex_nada); crea_textura(tex_nada, GL_LINEAR); p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, &negro); }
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
        } else if (m[0] == M_CUADRO && m[1] >= 12) {
            double a = us(); camara_mira(); if (!cuadro(b, m[1])) fin("fotograma mal formado");
#ifdef VENTANA
            if (dp.listo) { double g = dp_ensena(turno); ultimo = turno; turno = (turno + 1) % BUFFERS; uint32_t r[4] = { u[0], g - a, us() - a, 0 }; manda(R_CUADRO, r, sizeof r); continue; }
#endif
            p_glFinish(); camara_devuelve(); double g = us();
            int mal = ENTREGA(turno); ultimo = turno; turno = (turno + 1) % BUFFERS;
            uint32_t r[4] = { u[0], g - a, us() - a, mal }; manda(R_CUADRO, r, sizeof r);
#ifdef DEMO
            double ya = us(); if (!cuantos) t_ini = ya; else { t_gpu += g - a; if (cuantos > 5) { if (ya - t_ant > peor) peor = ya - t_ant; lentos += ya - t_ant > 17500; } }
            t_ant = ya; cuantos++; if (mal) fprintf(stderr, "motor: panel %s\n", strerror(mal));
#endif
#ifdef VENTANA
        } else if (m[0] == M_CALLA) { callado = 1;
        } else if (m[0] == M_PANEL) { uint32_t r = dp_abre(); callado = 1; manda(R_PANEL, &r, 4);
        } else if (m[0] == M_GIRO && m[1] == 12) {
            // El lienzo pasa a medir otra cosa: lo hecho con el tamaño de antes no sirve.
            if (!u[0] || !u[1] || u[0] > 4096 || u[1] > 4096) fin("tamaño imposible");
            W = u[0]; H = u[1]; giro = u[2]; ultimo = -1;
            for (int i = 0; i < CAPAS; i++) if (capas[i].tex) { p_glDeleteFramebuffers(1, &capas[i].fb); p_glDeleteTextures(1, &capas[i].tex); capas[i] = (struct capa_hecha){ 0 }; }
            abre_panel();
            for (int q = 0; q < PROGRAMAS; q++) { p_glUseProgram(programa[q]); p_glUniform2f(p_glGetUniformLocation(programa[q], "pantalla"), W, H); }
#endif
        } else if (m[0] == M_VIVO && m[1] >= 12) { g_abre(u[0], u[1], u[2], u + 3, m[1] / 4 - 3);
        } else if (m[0] == M_GLES && m[1] >= 4) { g_cuadro(u[0], u + 1, m[1] / 4 - 1);
        } else if (m[0] == M_LEE) {
            char *z = calloc(W * H, 4); if (!z) fin("sin memoria");
            if (ultimo >= 0) { p_glBindFramebuffer(GL_FRAMEBUFFER, lienzo[ultimo]); p_glReadPixels(0, 0, W, H, GL_RGBA, GL_UNSIGNED_BYTE, z); }
            manda(R_PIXELES, z, W * H * 4); free(z);
        } else fin("orden desconocida");
    }
#ifdef DEMO
    fprintf(stderr, "motor: %d fotogramas, %.1f fps, GPU %.2f ms, peor %.1f ms, tarde %d\n", cuantos, (cuantos - 1) * 1e6 / (t_ant - t_ini), t_gpu / 1e3 / (cuantos - 1), peor / 1e3, lentos);
#endif
    _exit(0);
}
