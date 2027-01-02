// OpenGL ES 2 a distancia: una app dibuja en su propio lienzo y su contexto, y
// el resultado es una imagen más (orden VIVO). Las órdenes llegan en palabras:
// número, cuántas palabras siguen y los datos. La pareja es `vm/src/gles2.rs`.
#pragma once
#define VIVOS 4
#define GLES_F(F) F(glBindAttribLocation) F(glBindTexture) F(glBlendColor) F(glBlendEquation) F(glBlendEquationSeparate) F(glBlendFunc) F(glBlendFuncSeparate) F(glBufferSubData) F(glClearDepthf) \
    F(glClearStencil) F(glColorMask) F(glCopyTexImage2D) F(glCopyTexSubImage2D) F(glCullFace) F(glDeleteBuffers) F(glDeleteProgram) F(glDeleteShader) F(glDepthRangef) F(glDetachShader) \
    F(glDisableVertexAttribArray) F(glDrawArrays) F(glDrawElements) F(glFrontFace) F(glGenerateMipmap) F(glGetAttribLocation) F(glGetShaderiv) F(glGetProgramInfoLog) F(glLineWidth) F(glPolygonOffset) F(glSampleCoverage) F(glScissor) \
    F(glStencilFunc) F(glStencilMask) F(glStencilOp) F(glTexParameterf) F(glTexSubImage2D) F(glUniform1fv) F(glUniform2fv) F(glUniform3fv) F(glUniform4fv) F(glUniform1iv) F(glUniform2iv) F(glUniform3iv) F(glUniform4iv) \
    F(glUniformMatrix2fv) F(glUniformMatrix3fv) F(glUniformMatrix4fv) F(glVertexAttrib4fv)
#define DECLARA_E(n) static __typeof__(&n) e_##n;
GLES_F(DECLARA_E)
enum { N_BUFER, N_TEXTURA, N_LIENZO, N_RELIEVE, N_PROGRAMA, N_SOMBRA, N_UNIFORME, N_ATRIBUTO, NOMBRES };
struct vivo {
    uint32_t id; int w, h; EGLContext ctx; GLuint tex, fb, prof;
    GLuint *de[NOMBRES]; uint32_t cabe[NOMBRES];  // número de la app -> el de verdad
    void *suyo[32]; GLuint indices;               // datos que la app tenía en su memoria
};
static struct vivo vivos[VIVOS];
static EGLDisplay g_d; static EGLConfig g_c; static EGLContext g_x; static EGLSurface g_s;
static EGLContext (*g_crea)(EGLDisplay, EGLConfig, EGLContext, const EGLint *);
static EGLBoolean (*g_usa)(EGLDisplay, EGLSurface, EGLSurface, EGLContext), (*g_borra)(EGLDisplay, EGLContext);

static struct vivo *vivo(uint32_t id) { for (int i = 0; i < VIVOS; i++) if (vivos[i].id == id && id) return &vivos[i]; return 0; }
static void g_pon(struct vivo *v, int k, uint32_t n, GLuint que) {
    if (n > 1 << 20) return;
    if (n >= v->cabe[k]) { uint32_t c = (n + 1) * 2 + 64; v->de[k] = realloc(v->de[k], c * sizeof(GLuint)); if (!v->de[k]) fin("sin memoria"); memset(v->de[k] + v->cabe[k], k == N_UNIFORME || k == N_ATRIBUTO ? 255 : 0, (c - v->cabe[k]) * sizeof(GLuint)); v->cabe[k] = c; }
    v->de[k][n] = que;
}
static GLuint g_da(struct vivo *v, int k, uint32_t n) { return n < v->cabe[k] ? v->de[k][n] : k == N_UNIFORME || k == N_ATRIBUTO ? ~0u : 0; }
/// El de verdad; si la app lo estrena al usarlo, se crea.
static GLuint g_nace(struct vivo *v, int k, uint32_t n) {
    if (!n) return k == N_LIENZO ? v->fb : 0;
    GLuint g = g_da(v, k, n); if (g) return g;
    if (k == N_BUFER) p_glGenBuffers(1, &g); else if (k == N_TEXTURA) p_glGenTextures(1, &g); else if (k == N_LIENZO) p_glGenFramebuffers(1, &g); else if (k == N_RELIEVE) p_glGenRenderbuffers(1, &g);
    g_pon(v, k, n, g); return g;
}
static void g_cierra(struct vivo *v) {
    if (!v->id) return;
    g_usa(g_d, g_s, g_s, g_x); p_glDeleteTextures(1, &v->tex); g_borra(g_d, v->ctx);
    for (int k = 0; k < NOMBRES; k++) free(v->de[k]);
    for (int i = 0; i < 32; i++) free(v->suyo[i]);
    memset(v, 0, sizeof *v);
}
/// Una secuencia de órdenes. El contexto de la app ya está puesto.
static void g_hace(struct vivo *v, const uint32_t *b, uint32_t n) {
#define F_(k) (((const float *)a)[k])
    for (uint32_t i = 0; i + 2 <= n;) {
        uint32_t op = b[i], m = b[i + 1]; const uint32_t *a = b + i + 2; i += 2;
        if (m > n - i) return; i += m;
        uint32_t z[16] = { 0 }; if (m < 16) { memcpy(z, a, m * 4); if (m < 12) a = z; }  // las cortas, sin salirse
        switch (op) {
        case 1: p_glActiveTexture(a[0]); break;
        case 2: p_glAttachShader(g_da(v, N_PROGRAMA, a[0]), g_da(v, N_SOMBRA, a[1])); break;
        case 3: e_glBindAttribLocation(g_da(v, N_PROGRAMA, a[0]), a[1], (const char *)(a + 2)); break;
        case 4: p_glBindBuffer(a[0], g_nace(v, N_BUFER, a[1])); if (a[0] == GL_ELEMENT_ARRAY_BUFFER) v->indices = a[1]; break;
        case 5: p_glBindFramebuffer(a[0], g_nace(v, N_LIENZO, a[1])); break;
        case 6: p_glBindRenderbuffer(a[0], g_nace(v, N_RELIEVE, a[1])); break;
        case 7: p_glBindTexture(a[0], g_nace(v, N_TEXTURA, a[1])); break;
        case 8: e_glBlendColor(F_(0), F_(1), F_(2), F_(3)); break;
        case 9: e_glBlendEquation(a[0]); break;
        case 10: e_glBlendEquationSeparate(a[0], a[1]); break;
        case 11: p_glBlendFunc(a[0], a[1]); break;
        case 12: e_glBlendFuncSeparate(a[0], a[1], a[2], a[3]); break;
        case 13: if (a[1] <= (m - 4) * 4 || !a[3]) p_glBufferData(a[0], a[1], a[3] ? a + 4 : 0, a[2]); break;
        case 14: if (a[2] <= (m - 3) * 4) e_glBufferSubData(a[0], a[1], a[2], a + 3); break;
        case 16: p_glClear(a[0]); break;
        case 17: p_glClearColor(F_(0), F_(1), F_(2), F_(3)); break;
        case 18: e_glClearDepthf(F_(0)); break;
        case 19: e_glClearStencil(a[0]); break;
        case 20: e_glColorMask(a[0], a[1], a[2], a[3]); break;
        case 21: {
            GLuint s = g_da(v, N_SOMBRA, a[0]); GLint ok = 1; char t[600] = ""; p_glCompileShader(s); e_glGetShaderiv(s, GL_COMPILE_STATUS, &ok);
            if (!ok) { p_glGetShaderInfoLog(s, sizeof t, 0, t); fprintf(stderr, "motor: ES2: sombreador %u: %s\n", a[0], t); } break; }
        case 22: e_glCopyTexImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]); break;
        case 23: e_glCopyTexSubImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]); break;
        case 24: g_pon(v, N_PROGRAMA, a[0], p_glCreateProgram()); break;
        case 25: g_pon(v, N_SOMBRA, a[1], p_glCreateShader(a[0])); break;
        case 26: e_glCullFace(a[0]); break;
        case 27: { GLuint g = g_da(v, N_BUFER, a[0]); if (g) e_glDeleteBuffers(1, &g); g_pon(v, N_BUFER, a[0], 0); break; }
        case 28: { GLuint g = g_da(v, N_LIENZO, a[0]); if (g) p_glDeleteFramebuffers(1, &g); g_pon(v, N_LIENZO, a[0], 0); break; }
        case 29: e_glDeleteProgram(g_da(v, N_PROGRAMA, a[0])); g_pon(v, N_PROGRAMA, a[0], 0); break;
        case 30: { GLuint g = g_da(v, N_RELIEVE, a[0]); if (g) p_glDeleteRenderbuffers(1, &g); g_pon(v, N_RELIEVE, a[0], 0); break; }
        case 31: e_glDeleteShader(g_da(v, N_SOMBRA, a[0])); g_pon(v, N_SOMBRA, a[0], 0); break;
        case 32: { GLuint g = g_da(v, N_TEXTURA, a[0]); if (g) p_glDeleteTextures(1, &g); g_pon(v, N_TEXTURA, a[0], 0); break; }
        case 33: p_glDepthFunc(a[0]); break;
        case 34: p_glDepthMask(a[0]); break;
        case 35: e_glDepthRangef(F_(0), F_(1)); break;
        case 36: e_glDetachShader(g_da(v, N_PROGRAMA, a[0]), g_da(v, N_SOMBRA, a[1])); break;
        case 37: p_glDisable(a[0]); break;
        case 38: { GLuint g = g_da(v, N_ATRIBUTO, a[0]); if (g < 32) e_glDisableVertexAttribArray(g); break; }
        case 39: e_glDrawArrays(a[0], a[1], a[2]); break;
        case 40: e_glDrawElements(a[0], a[1], a[2], (const void *)(uintptr_t)a[3]); break;
        case 41: p_glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, 0); e_glDrawElements(a[0], a[1], a[2], a + 3); p_glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, g_nace(v, N_BUFER, v->indices)); break;
        case 42: p_glEnable(a[0]); break;
        case 43: { GLuint g = g_da(v, N_ATRIBUTO, a[0]); if (g < 32) p_glEnableVertexAttribArray(g); break; }
        case 44: p_glFramebufferRenderbuffer(a[0], a[1], a[2], g_nace(v, N_RELIEVE, a[3])); break;
        case 45: p_glFramebufferTexture2D(a[0], a[1], a[2], g_nace(v, N_TEXTURA, a[3]), a[4]); break;
        case 46: e_glFrontFace(a[0]); break;
        case 47: e_glGenerateMipmap(a[0]); break;
        case 48: g_pon(v, N_ATRIBUTO, a[1], e_glGetAttribLocation(g_da(v, N_PROGRAMA, a[0]), (const char *)(a + 2))); break;
        case 49: g_pon(v, N_UNIFORME, a[1], p_glGetUniformLocation(g_da(v, N_PROGRAMA, a[0]), (const char *)(a + 2))); break;
        case 51: e_glLineWidth(F_(0)); break;
        case 52: {
            GLuint p = g_da(v, N_PROGRAMA, a[0]); GLint ok = 1; char t[600] = ""; p_glLinkProgram(p); p_glGetProgramiv(p, GL_LINK_STATUS, &ok);
            if (!ok) { e_glGetProgramInfoLog(p, sizeof t, 0, t); fprintf(stderr, "motor: ES2: programa %u: %s\n", a[0], t); } break; }
        case 53: p_glPixelStorei(a[0], a[1]); break;
        case 54: e_glPolygonOffset(F_(0), F_(1)); break;
        case 55: p_glRenderbufferStorage(a[0], a[1], a[2], a[3]); break;
        case 56: e_glSampleCoverage(F_(0), a[1]); break;
        case 57: e_glScissor(a[0], a[1], a[2], a[3]); break;
        case 58: { const char *t = (const char *)(a + 1); p_glShaderSource(g_da(v, N_SOMBRA, a[0]), 1, &t, 0); break; }
        case 59: e_glStencilFunc(a[0], a[1], a[2]); break;
        case 60: e_glStencilMask(a[0]); break;
        case 61: e_glStencilOp(a[0], a[1], a[2]); break;
        case 62: p_glTexImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8] ? a + 9 : 0); break;
        case 63: e_glTexParameterf(a[0], a[1], F_(2)); break;
        case 64: p_glTexParameteri(a[0], a[1], a[2]); break;
        case 65: e_glTexSubImage2D(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a + 8); break;
        case 66: { GLint l = g_da(v, N_UNIFORME, a[0]); const float *f = (const float *)(a + 3); if (l < 0) break;
            if (a[1] == 1) e_glUniform1fv(l, a[2], f); else if (a[1] == 2) e_glUniform2fv(l, a[2], f); else if (a[1] == 3) e_glUniform3fv(l, a[2], f); else e_glUniform4fv(l, a[2], f); break; }
        case 67: { GLint l = g_da(v, N_UNIFORME, a[0]); const GLint *f = (const GLint *)(a + 3); if (l < 0) break;
            if (a[1] == 1) e_glUniform1iv(l, a[2], f); else if (a[1] == 2) e_glUniform2iv(l, a[2], f); else if (a[1] == 3) e_glUniform3iv(l, a[2], f); else e_glUniform4iv(l, a[2], f); break; }
        case 68: { GLint l = g_da(v, N_UNIFORME, a[0]); const float *f = (const float *)(a + 4); if (l < 0) break;
            if (a[1] == 2) e_glUniformMatrix2fv(l, a[2], a[3], f); else if (a[1] == 3) e_glUniformMatrix3fv(l, a[2], a[3], f); else e_glUniformMatrix4fv(l, a[2], a[3], f); break; }
        case 69: p_glUseProgram(g_da(v, N_PROGRAMA, a[0])); break;
        case 70: { GLuint g = g_da(v, N_ATRIBUTO, a[0]); if (g < 32) e_glVertexAttrib4fv(g, (const float *)(a + 1)); break; }
        case 71: { GLuint g = g_da(v, N_ATRIBUTO, a[0]); if (g < 32) p_glVertexAttribPointer(g, a[1], a[2], a[3], a[4], (const void *)(uintptr_t)a[5]); break; }
        case 72: { GLuint g = g_da(v, N_ATRIBUTO, a[0]); if (g >= 32) break;
            size_t t = (m - 5) * 4; free(v->suyo[g]); if (!(v->suyo[g] = malloc(t + 4))) fin("sin memoria"); memcpy(v->suyo[g], a + 5, t);
            p_glBindBuffer(GL_ARRAY_BUFFER, 0); p_glVertexAttribPointer(g, a[1], a[2], a[3], a[4], v->suyo[g]); break; }
        case 73: p_glViewport(a[0], a[1], a[2], a[3]); break;
        }
    }
#undef F_
}
/// Un lienzo nuevo (o el mismo desde cero): ancho, alto y lo que preparó la app.
static void g_abre(uint32_t id, int w, int h, const uint32_t *b, uint32_t n) {
    struct vivo *v = vivo(id); if (v) g_cierra(v);
    v = 0; for (int i = 0; i < VIVOS; i++) if (!vivos[i].id) v = &vivos[i];
    if (!v) { v = &vivos[0]; g_cierra(v); }
    if (w < 1 || h < 1 || w > 4096 || h > 4096) return;
    v->id = id; v->w = w; v->h = h;
    p_glGenTextures(1, &v->tex); crea_textura(v->tex, GL_LINEAR); p_glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, 0); p_glFlush();
    EGLint xa[] = { EGL_CONTEXT_CLIENT_VERSION, 3, EGL_NONE };
    v->ctx = g_crea(g_d, g_c, g_x, xa); if (!v->ctx || !g_usa(g_d, g_s, g_s, v->ctx)) { fprintf(stderr, "motor: ES2: sin contexto\n"); g_usa(g_d, g_s, g_s, g_x); v->id = 0; return; }
    p_glGenFramebuffers(1, &v->fb); p_glGenRenderbuffers(1, &v->prof); p_glBindRenderbuffer(GL_RENDERBUFFER, v->prof); p_glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH24_STENCIL8, w, h);
    p_glBindFramebuffer(GL_FRAMEBUFFER, v->fb); p_glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, v->tex, 0);
    p_glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_STENCIL_ATTACHMENT, GL_RENDERBUFFER, v->prof);
    if (p_glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) fprintf(stderr, "motor: ES2: lienzo incompleto\n");
    for (int i = 0; i < 16; i++) g_pon(v, N_ATRIBUTO, i, i);  // los que elige la propia app
    p_glViewport(0, 0, w, h); p_glClearColor(0, 0, 0, 0); p_glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    g_hace(v, b, n); GLenum e = p_glGetError(); if (e) fprintf(stderr, "motor: ES2: error %x al preparar\n", e);
    fprintf(stderr, "motor: ES2: lienzo %u de %dx%d\n", id, w, h);
    p_glFlush(); g_usa(g_d, g_s, g_s, g_x);
}
static void g_cuadro(uint32_t id, const uint32_t *b, uint32_t n) {
    static int quejas; struct vivo *v = vivo(id); if (!v || !g_usa(g_d, g_s, g_s, v->ctx)) return;
    g_hace(v, b, n); GLenum e = p_glGetError(); if (e && quejas++ < 5) fprintf(stderr, "motor: ES2: error %x al dibujar\n", e);
    p_glFlush(); g_usa(g_d, g_s, g_s, g_x);
}
static GLuint vivo_textura(uint32_t id) { struct vivo *v = vivo(id); return v ? v->tex : 0; }
