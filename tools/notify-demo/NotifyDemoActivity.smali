# NotifyDemo: app de prueba mínima (no es una app del corpus).
# Publica dos notificaciones como cualquier app Android 2:
# Notification + setLatestEventInfo + NotificationManager.notify,
# con PendingIntent a sí misma y FLAG_AUTO_CANCEL en la primera;
# la segunda es ongoing (sobrevive al Clear de la cortina).
.class public Les/raul/notifydemo/NotifyDemoActivity;
.super Landroid/app/Activity;

.method public constructor <init>()V
    .locals 0
    invoke-direct {p0}, Landroid/app/Activity;-><init>()V
    return-void
.end method

.method protected onCreate(Landroid/os/Bundle;)V
    .locals 9
    invoke-super {p0, p1}, Landroid/app/Activity;->onCreate(Landroid/os/Bundle;)V

    # TextView con el texto de la pantalla
    new-instance v0, Landroid/widget/TextView;
    invoke-direct {v0, p0}, Landroid/widget/TextView;-><init>(Landroid/content/Context;)V
    const-string v1, "NotifyDemo: mira la barra blanca de arriba y despliega la cortina"
    invoke-virtual {v0, v1}, Landroid/widget/TextView;->setText(Ljava/lang/CharSequence;)V
    invoke-virtual {p0, v0}, Landroid/app/Activity;->setContentView(Landroid/view/View;)V

    # NotificationManager nm = getSystemService(NOTIFICATION_SERVICE)
    const-string v1, "notification"
    invoke-virtual {p0, v1}, Landroid/content/Context;->getSystemService(Ljava/lang/String;)Ljava/lang/Object;
    move-result-object v2
    check-cast v2, Landroid/app/NotificationManager;

    # PendingIntent pi = PendingIntent.getActivity(this, 0, new Intent(this, NotifyDemoActivity.class), 0)
    new-instance v3, Landroid/content/Intent;
    const-class v4, Les/raul/notifydemo/NotifyDemoActivity;
    invoke-direct {v3, p0, v4}, Landroid/content/Intent;-><init>(Landroid/content/Context;Ljava/lang/Class;)V
    const/4 v4, 0x0
    invoke-static {p0, v4, v3, v4}, Landroid/app/PendingIntent;->getActivity(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;
    move-result-object v5

    # Notification n = new Notification(0, ticker, System.currentTimeMillis())
    invoke-static {}, Ljava/lang/System;->currentTimeMillis()J
    move-result-wide v6
    new-instance v1, Landroid/app/Notification;
    const/4 v3, 0x0
    const-string v4, "NotifyDemo: hola desde la barra"
    invoke-direct {v1, v3, v4, v6, v7}, Landroid/app/Notification;-><init>(ILjava/lang/CharSequence;J)V
    # n.flags = FLAG_AUTO_CANCEL (16)
    const/16 v3, 0x10
    iput v3, v1, Landroid/app/Notification;->flags:I
    # n.setLatestEventInfo(this, title, text, pi)
    const-string v3, "NotifyDemo"
    const-string v4, "Pulsa para abrir la app de prueba"
    invoke-virtual {v1, p0, v3, v4, v5}, Landroid/app/Notification;->setLatestEventInfo(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V
    # nm.notify(1, n)
    const/4 v3, 0x1
    invoke-virtual {v2, v3, v1}, Landroid/app/NotificationManager;->notify(ILandroid/app/Notification;)V

    # Segunda notificación ongoing (FLAG_ONGOING_EVENT = 2)
    invoke-static {}, Ljava/lang/System;->currentTimeMillis()J
    move-result-wide v6
    new-instance v1, Landroid/app/Notification;
    const/4 v3, 0x0
    const-string v4, ""
    invoke-direct {v1, v3, v4, v6, v7}, Landroid/app/Notification;-><init>(ILjava/lang/CharSequence;J)V
    const/4 v3, 0x2
    iput v3, v1, Landroid/app/Notification;->flags:I
    const-string v3, "Descarga de prueba"
    const-string v4, "Ongoing: sobrevive al Clear"
    invoke-virtual {v1, p0, v3, v4, v5}, Landroid/app/Notification;->setLatestEventInfo(Landroid/content/Context;Ljava/lang/CharSequence;Ljava/lang/CharSequence;Landroid/app/PendingIntent;)V
    const/4 v3, 0x2
    invoke-virtual {v2, v3, v1}, Landroid/app/NotificationManager;->notify(ILandroid/app/Notification;)V

    return-void
.end method
