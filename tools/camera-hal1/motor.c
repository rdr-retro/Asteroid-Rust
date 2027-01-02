// Motor de cámara para teléfonos de Android 4 y 5: el controlador del
// fabricante (interfaz 1), cargado sin servicios de Android. Se ejecuta con
// su /system y, si lo tiene, con el servicio de la cámara en marcha:
//   motor <camera.*.so> <gralloc.*.so>
// Órdenes por la entrada, una por línea:
//   abre N | lente N | ajustes clave=valor;... | vista | para | enfoca | foto | cierra
// Respuestas por la salida: tipo y bytes (32 bits) y datos (ver R_*).
#include <dlfcn.h>
#include <fcntl.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <ucontext.h>
#include <unistd.h>

enum { R_LISTA = 1, R_CUADRO = 2, R_FOCO = 3, R_FOTO = 4, R_FALLO = 5 };
enum { M_ERROR = 1, M_FOCO = 4, M_VISTA = 0x10, M_JPEG = 0x100 };
#define MAX 16
#ifdef CHIVATO
#define DI(...) fprintf(stderr, "## " __VA_ARGS__)
#else
#define DI(...)
#endif

// hardware/hardware.h, camera.h y gralloc.h de Android, solo lo que se usa.
typedef struct { uint32_t tag; uint16_t mv, hv; const char *id, *name, *author; void **methods; void *dso; uint32_t res[25]; void *fn[12]; } modulo;
typedef struct { uint32_t tag, version; void *module; uint32_t res[12]; int (*close)(void *); void *fn[8]; } equipo;
typedef struct memoria { void *data; size_t size; void *handle; void (*release)(struct memoria *); } memoria;
typedef const void *bufer;
typedef struct ventana {
    int (*dequeue)(struct ventana *, bufer **, int *);
    int (*enqueue)(struct ventana *, bufer *);
    int (*cancel)(struct ventana *, bufer *);
    int (*count)(struct ventana *, int);
    int (*geometry)(struct ventana *, int, int, int);
    int (*crop)(struct ventana *, int, int, int, int);
    int (*usage)(struct ventana *, int);
    int (*interval)(struct ventana *, int);
    int (*min)(const struct ventana *, int *);
    int (*lock)(struct ventana *, bufer *);
    int (*stamp)(struct ventana *, int64_t);
    void *mas[8];
} ventana;

static int salida;
static pthread_mutex_t escribe = PTHREAD_MUTEX_INITIALIZER, mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static equipo *cam, *gr; static modulo *hal; static void **op;
static int ancho = 640, alto = 480, viendo;

static void todo(const void *a, size_t n) { for (const char *p = a; n;) { ssize_t k = write(salida, p, n); if (k <= 0) _exit(0); p += k; n -= k; } }
static void manda(uint32_t tipo, const void *a, uint32_t n, const void *b, uint32_t m) {
    uint32_t c[2] = { tipo, n + m };
    pthread_mutex_lock(&escribe); todo(c, 8); todo(a, n); todo(b, m); pthread_mutex_unlock(&escribe);
}
static void falla(const char *que) { if (!que) que = "?"; fprintf(stderr, "%s\n", que); manda(R_FALLO, que, strlen(que), 0, 0); }

// ---- Memoria que pide el controlador ----

static void suelta(memoria *m) { if (!m) return; if (m->handle) munmap(m->data, m->size); else free(m->data); free(m); }
static memoria *pide(int fd, size_t uno, unsigned n, void *u) {
    DI("memoria %d %u x %u\n", fd, (unsigned)uno, n);
    memoria *m = calloc(1, sizeof *m); if (!m) return 0;
    m->size = uno * n; m->release = suelta;
    if (fd < 0) m->data = calloc(1, m->size);
    else { m->data = mmap(0, m->size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0); m->handle = m; if (m->data == MAP_FAILED) m->data = 0; }
    if (!m->data) { free(m); return 0; }
    return m;
}

// ---- La pantalla a la que cree pintar ----

// Reservar y librar memoria gráfica. HTC mete delante una suya (reservar con
// un tamaño a mano): se reconoce por el nombre y se salta.
static int RESERVA = 0, LIBRA = 1;
static struct { bufer b; int paso, libre; } cola[MAX];
static int n_cola = 6, g_w, g_h, g_f, g_uso = 0x33;
static void vacia(void) { for (int i = 0; i < MAX; i++) if (cola[i].b) { ((int (*)(void *, bufer))gr->fn[LIBRA])(gr, cola[i].b); cola[i].b = 0; } }
static int v_saca(ventana *v, bufer **b, int *paso) {
    pthread_mutex_lock(&mu);
    for (int vez = 0;; vez++) {
        for (int i = 0; i < n_cola; i++) {
            if (cola[i].b && !cola[i].libre) continue;
            if (!cola[i].b && ((int (*)(void *, int, int, int, int, bufer *, int *))gr->fn[RESERVA])(gr, g_w, g_h, g_f, g_uso, &cola[i].b, &cola[i].paso)) { fprintf(stderr, "sin memoria %dx%d f=%x uso=%x\n", g_w, g_h, g_f, g_uso); cola[i].b = 0; pthread_mutex_unlock(&mu); return -12; }
            DI("saca %d paso %d\n", i, cola[i].paso);
            cola[i].libre = 0; *b = &cola[i].b; *paso = cola[i].paso; pthread_mutex_unlock(&mu); return 0;
        }
        struct timespec t; clock_gettime(CLOCK_REALTIME, &t); t.tv_sec += 1;
        if (vez > 1 || pthread_cond_timedwait(&cv, &mu, &t) && vez) { pthread_mutex_unlock(&mu); return -16; }
    }
}
static int v_deja(ventana *v, bufer *b) {
    pthread_mutex_lock(&mu);
    for (int i = 0; i < MAX; i++) if (&cola[i].b == b) cola[i].libre = 1;
    pthread_cond_signal(&cv); pthread_mutex_unlock(&mu); return 0;
}
static int v_cuantos(ventana *v, int n) { DI("ventana de %d\n", n); pthread_mutex_lock(&mu); vacia(); n_cola = n > MAX ? MAX : n; pthread_mutex_unlock(&mu); return 0; }
static int v_forma(ventana *v, int w, int h, int f) { fprintf(stderr, "ventana %dx%d f=%x\n", w, h, f); pthread_mutex_lock(&mu); vacia(); g_w = w; g_h = h; g_f = f; pthread_mutex_unlock(&mu); return 0; }
static int v_corte(ventana *v, int a, int b, int c, int d) { return 0; }
static int v_uso(ventana *v, int u) { DI("uso %x\n", u); g_uso = u | 0x33; return 0; }
static int v_ritmo(ventana *v, int n) { return 0; }
static int v_minimo(const ventana *v, int *n) { *n = 2; return 0; }
static int v_cierra(ventana *v, bufer *b) { return 0; }
static int v_hora(ventana *v, int64_t t) { return 0; }
static ventana pantalla = { v_saca, v_deja, v_deja, v_cuantos, v_forma, v_corte, v_uso, v_ritmo, v_minimo, v_cierra, v_hora };

// ---- Avisos ----

static void avisa(int que, int a, int b, void *u) {
    if (que == M_FOCO) { uint32_t si = a != 0; manda(R_FOCO, &si, 4, 0, 0); }
    else if (que == M_ERROR) { fprintf(stderr, "error del controlador: %d %d\n", a, b); falla("error del controlador"); }
}
static void datos(int que, const memoria *m, unsigned i, void *meta, void *u) {
    if (!m || !m->data) return;
    if (que & M_VISTA) {
        // `index` cuenta imágenes de este tamaño dentro de la memoria.
        size_t n = ancho * alto * 3 / 2; uint32_t c[2] = { ancho, alto };
        if (m->size >= n * (i + 1)) manda(R_CUADRO, c, 8, (char *)m->data + n * i, n);
    } else if (que & M_JPEG) { manda(R_FOTO, m->data, m->size, 0, 0); }
}
static void datos_hora(int64_t t, int que, const memoria *m, unsigned i, void *u) {}

// ---- Lo que el controlador pide a los servicios de Android ----
// Otros módulos del fabricante (`copybit`…): Android los elige por el chip, que
// lee de sus propiedades. Aquí, el mismo apellido que el de la cámara.
static char chip[64] = "default";
int hw_get_module(const char *id, const void **m) {
    const char *nombres[] = { chip, "default" }; *m = 0;
    for (int i = 0; i < 2; i++) {
        char p[200]; snprintf(p, sizeof p, "/system/lib/hw/%s.%s.so", id, nombres[i]);
        void *l = access(p, R_OK) ? 0 : dlopen(p, RTLD_NOW);
        if (l && (*m = dlsym(l, "HMI"))) return 0;
    }
    fprintf(stderr, "sin módulo %s\n", id); return -2;
}
// Mira el acelerómetro (`android::SensorManager`) para decidir cuándo enfocar.
// Aquí no hay servicio: se le contesta que no hay sensor y una cola siempre vacía.

void *nada_crea(void *yo) __asm__("_ZN7android13SensorManagerC1Ev"); void *nada_crea(void *yo) { return yo; }
const void *nada_sensor(void *yo, int t) __asm__("_ZN7android13SensorManager16getDefaultSensorEi"); const void *nada_sensor(void *yo, int t) { return 0; }
void nada_cola(void **fuera, void *yo) __asm__("_ZN7android13SensorManager16createEventQueueEv"); void nada_cola(void **fuera, void *yo) { *fuera = 0; }
int nada_fd(void *yo) __asm__("_ZNK7android16SensorEventQueue5getFdEv");
int nada_fd(void *yo) { static int t[2] = { -1, -1 }; if (t[0] < 0) pipe(t); return t[0]; }
int nada_lee(void *yo, void *e, unsigned n) __asm__("_ZN7android16SensorEventQueue4readEP12ASensorEventj"); int nada_lee(void *yo, void *e, unsigned n) { return 0; }
int nada_pon(void *yo, void *s) __asm__("_ZNK7android16SensorEventQueue12enableSensorEPKNS_6SensorE"); int nada_pon(void *yo, void *s) { return 0; }
int nada_quita(void *yo, void *s) __asm__("_ZNK7android16SensorEventQueue13disableSensorEPKNS_6SensorE"); int nada_quita(void *yo, void *s) { return 0; }
int nada_ritmo(void *yo, void *s, long long n) __asm__("_ZNK7android16SensorEventQueue12setEventRateEPKNS_6SensorEx"); int nada_ritmo(void *yo, void *s, long long n) { return 0; }

// ---- Órdenes ----

#define OP(i, ...) ((int (*)())op[i])(cam, ##__VA_ARGS__)
enum { VENTANA, AVISOS, PON, QUITA, PUESTO, VISTA, PARA, EN_VISTA, META, GRABA, NO_GRABA, GRABANDO, SUELTA_V, ENFOCA, NO_ENFOCA, FOTO, NO_FOTO, AJUSTA, AJUSTES, LIBRA_AJ, MANDA, SUELTA };

static char *lee(void) { char *s = (char *)OP(AJUSTES); DI("leídos %p\n", s); char *c = s ? strdup(s) : 0; if (s && op[LIBRA_AJ]) ((void (*)(void *, char *))op[LIBRA_AJ])(cam, s); return c; }
static void cierra(void) {
    if (!cam) return;
    DI("parar\n"); OP(PARA); DI("soltar\n"); OP(SUELTA); DI("cerrar\n"); cam->close(cam); viendo = 0; DI("cerrada\n"); cam = 0; op = 0;
    pthread_mutex_lock(&mu); vacia(); pthread_mutex_unlock(&mu);
}
static int lente;
static int abre(void) {
    if (cam) return 1;
    char cual[2] = { '0' + lente, 0 };
    int mal = ((int (*)(void *, const char *, void *))hal->methods[0])(hal, cual, &cam);
    if (mal || !cam) { cam = 0; fprintf(stderr, "abrir: %d\n", mal); return 0; }
    op = cam->fn[0]; DI("abierta\n");
    ((void (*)())op[AVISOS])(cam, avisa, datos, datos_hora, pide, 0);
    DI("avisos\n"); OP(PON, M_ERROR | M_FOCO | M_JPEG); DI("listo\n");
    return 1;
}
// Los ajustes del controlador, con los de la app encima si los conoce.
static void ajusta(char *nuevos) {
    char *viejo = lee(); if (!viejo) return;
    size_t cabe = strlen(viejo) + strlen(nuevos) + 64; char *o = calloc(1, cabe), *p, *q;
    for (p = strtok_r(viejo, ";", &q); p; p = strtok_r(0, ";", &q)) {
        char *i = strchr(p, '='); if (!i) continue;
        size_t k = i - p + 1; const char *v = 0;
        for (const char *s = nuevos; s; s = strchr(s, ';'), s = s ? s + 1 : 0) if (!strncmp(s, p, k)) v = s;
        if (v && strncmp(p, "preview-format", 14)) strncat(o, v, strcspn(v, ";")); else strcat(o, p);
        strcat(o, ";");
    }
    // La app puede mandar una que el controlador no enseña hasta que se pone.
    const char *r = strstr(nuevos, "rotation="); if (r && (r == nuevos || r[-1] == ';') && !strstr(o, ";rotation=")) strncat(o, r, strcspn(r, ";"));
    size_t n = strlen(o); if (n && o[n - 1] == ';') o[n - 1] = 0;
    int mal = OP(AJUSTA, o); if (mal) fprintf(stderr, "ajustes rechazados (%d)\n", mal);
    free(o); free(viejo);
    if ((o = lee())) { char *s = strstr(o, "preview-size="); if (s) sscanf(s, "preview-size=%dx%d", &ancho, &alto); free(o); }
}
static void orden(const char *l) {
    if (!strncmp(l, "abre", 4)) { int n = l[4] ? atoi(l + 5) : 0; if (cam && n != lente) cierra(); lente = n; if (!abre()) falla("no se pudo abrir"); return; }
    if (!strncmp(l, "lente ", 6)) {
        // La otra cámara; si se estaba viendo, se sigue viendo.
        int n = atoi(l + 6), v = viendo; if (n == lente && cam) return;
        cierra(); lente = n; if (!abre()) { falla("no se pudo abrir"); return; }
        if (v) orden("vista");
        return;
    }
    if (!cam) return;
    if (!strncmp(l, "ajustes ", 8)) ajusta((char *)l + 8);
    else if (!strcmp(l, "vista")) {
        OP(VENTANA, &pantalla); OP(PON, M_VISTA); int mal = OP(VISTA); viendo = !mal; fprintf(stderr, "vista: %d\n", mal); if (mal) falla("sin vista previa");
    } else if (!strcmp(l, "para")) { OP(QUITA, M_VISTA); OP(PARA); viendo = 0; }
    else if (!strcmp(l, "enfoca")) { if (OP(ENFOCA)) { uint32_t si = 0; manda(R_FOCO, &si, 4, 0, 0); } }
    else if (!strcmp(l, "foto")) {
        // Solo dispara con la imagen en marcha.
        if (!viendo) { OP(VENTANA, &pantalla); viendo = !OP(VISTA); usleep(700000); }
        OP(QUITA, M_VISTA); OP(PON, M_JPEG); int mal = OP(FOTO); fprintf(stderr, "foto: %d\n", mal); if (mal) falla("sin foto"); }
    else if (!strcmp(l, "cierra")) cierra();
}

// Si el controlador se cae, que quede dicho dónde.
static void caida(int n, siginfo_t *i, void *u) {
    ucontext_t *c = u; unsigned a[2] = { c->uc_mcontext.arm_pc, c->uc_mcontext.arm_lr };
    for (int k = 0; k < 2; k++) { Dl_info d = { 0 }; dladdr((void *)a[k], &d); fprintf(stderr, "caída %d en %s+%x (%s) dir=%p\n", n, d.dli_fname ? d.dli_fname : "?", a[k] - (unsigned)d.dli_fbase, d.dli_sname ? d.dli_sname : "?", i->si_addr); }
    _exit(128 + n);
}

int main(int c, char **v) {
    struct sigaction sa = { .sa_sigaction = caida, .sa_flags = SA_SIGINFO }; sigaction(SIGSEGV, &sa, 0); sigaction(SIGBUS, &sa, 0); sigaction(SIGABRT, &sa, 0); sigaction(SIGILL, &sa, 0);
    signal(SIGPIPE, SIG_IGN); setvbuf(stderr, 0, _IONBF, 0);
    salida = fcntl(1, F_DUPFD_CLOEXEC, 10); dup2(2, 1);
    if (c < 3) { falla("faltan los controladores"); return 1; }
    const char *p = strrchr(v[1], '/'); p = p ? strchr(p, '.') : 0; if (p) sscanf(p + 1, "%63[^.]", chip);
    void *g = dlopen(v[2], RTLD_NOW), *h = g ? dlopen(v[1], RTLD_NOW) : 0;
    if (!h) { falla(dlerror()); return 1; }
    modulo *gm = dlsym(g, "HMI"); hal = dlsym(h, "HMI");
    if (((int (*)(void *, const char *, void *))gm->methods[0])(gm, "gpu0", &gr) || !gr) { falla("sin memoria gráfica"); return 1; }
    Dl_info d = { 0 }; if (dladdr(gr->fn[0], &d) && d.dli_sname && strstr(d.dli_sname, "alloc_size")) { RESERVA++; LIBRA++; }
    int hay = ((int (*)(void))hal->fn[0])(); fprintf(stderr, "cámaras: %d\n", hay);
    // Lo que sabe hacer cada una, una por línea; primero la de atrás.
    char *t = calloc(1, 1);
    for (lente = 0; lente < (hay > 2 ? 2 : hay); lente++) {
        char *a = abre() ? lee() : 0; cierra();
        if (!a) { if (lente) break; falla("el sensor no responde"); return 1; }
        t = realloc(t, strlen(t) + strlen(a) + 2); if (lente) strcat(t, "\n"); strcat(t, a); free(a);
    }
    lente = 0; manda(R_LISTA, t, strlen(t), 0, 0); free(t);
    char *l = 0; size_t cabe = 0;
    while (getline(&l, &cabe, stdin) > 0) { l[strcspn(l, "\n")] = 0; orden(l); }
    cierra(); _exit(0);
}
