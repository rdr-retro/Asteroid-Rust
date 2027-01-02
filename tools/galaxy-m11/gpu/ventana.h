// La pantalla de Android 4 y 5 sin servicios: `libui` da una ventana que es
// toda la pantalla y el controlador intercambia sus imágenes.
#pragma once
static EGLDisplay v_d; static EGLSurface v_s; static EGLint v_w, v_h;
static EGLBoolean (*v_cambia)(EGLDisplay, EGLSurface);
static void abre_ventana(void *egl, EGLDisplay d, EGLConfig c, EGLContext x) {
    void *ui = dlopen("libui.so", RTLD_NOW); if (!ui) fin(dlerror());
    EGLNativeWindowType (*crea)(void) = dlsym(ui, "android_createDisplaySurface"); if (!crea) fin("sin android_createDisplaySurface");
    EGLNativeWindowType w = crea(); if (!w) fin("sin ventana de pantalla");
#define E_(n) __typeof__(&n) p_##n = (__typeof__(&n))dlsym(egl, #n); if (!p_##n) fin("falta " #n);
    E_(eglCreateWindowSurface) E_(eglMakeCurrent) E_(eglQuerySurface) E_(eglSwapInterval) E_(eglGetError)
    v_cambia = dlsym(egl, "eglSwapBuffers");
    if (!(v_s = p_eglCreateWindowSurface(d, c, w, 0))) { fprintf(stderr, "motor: eglCreateWindowSurface %x\n", p_eglGetError()); fin("sin superficie"); }
    if (!p_eglMakeCurrent(v_d = d, v_s, v_s, x)) fin("la ventana no se deja usar");
    p_eglQuerySurface(d, v_s, EGL_WIDTH, &v_w); p_eglQuerySurface(d, v_s, EGL_HEIGHT, &v_h); p_eglSwapInterval(d, 1);
    fprintf(stderr, "motor: pantalla de %dx%d\n", v_w, v_h);
}
static int giro, callado; static GLuint v_prog; static GLint v_lado;
/// El programa que pone el lienzo en la pantalla, agrandado y girado.
static void prepara_pantalla(void) {
    const char *f[2] = {
        "#version 300 es\nprecision highp float; uniform int lado; out vec2 u; void main(){ vec2 q=vec2(gl_VertexID&1,gl_VertexID>>1); gl_Position=vec4(q*2.-1.,0,1);"
        // `a`: el punto de la pantalla, desde arriba a la izquierda. Con 8 de más el
        // destino es otro lienzo, que ya empieza por arriba.
        " vec2 a=lado>7?q:vec2(q.x,1.-q.y); int l=lado&7; u=l==1?vec2(a.y,1.-a.x):l==3?vec2(1.-a.y,a.x):a; }",
        "#version 300 es\nprecision mediump float; uniform sampler2D t; in highp vec2 u; out vec4 o; void main(){ o=vec4(texture(t,u).rgb,1); }" };
    v_prog = p_glCreateProgram(); GLint ok = 0;
    for (int i = 0; i < 2; i++) { GLuint s = p_glCreateShader(i ? GL_FRAGMENT_SHADER : GL_VERTEX_SHADER); p_glShaderSource(s, 1, &f[i], 0); p_glCompileShader(s); p_glAttachShader(v_prog, s); }
    p_glLinkProgram(v_prog); p_glGetProgramiv(v_prog, GL_LINK_STATUS, &ok); if (!ok) fin("el programa de pantalla no enlaza");
    p_glUseProgram(v_prog); p_glUniform1i(p_glGetUniformLocation(v_prog, "t"), 0); v_lado = p_glGetUniformLocation(v_prog, "lado");
}
static int ensena(int i) {
    if (callado) return 0;
    p_glBindFramebuffer(GL_FRAMEBUFFER, 0); p_glViewport(0, 0, v_w, v_h); p_glDisable(GL_BLEND);
    p_glUseProgram(v_prog); p_glUniform1i(v_lado, giro); p_glBindTexture(GL_TEXTURE_2D, tex_lienzo[i]);
    p_glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, 1);
    p_glEnable(GL_BLEND);
    return v_cambia(v_d, v_s) ? 0 : EIO;
}
