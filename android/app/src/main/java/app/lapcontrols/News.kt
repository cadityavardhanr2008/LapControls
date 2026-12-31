package app.lapcontrols

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification

/** Counts what is waiting in each app, for the marks in the apps tile. What a notification says is never read. Android asks the person first. */
class News : NotificationListenerService() {
    override fun onListenerConnected() = count()
    override fun onNotificationPosted(new: StatusBarNotification) = count()
    override fun onNotificationRemoved(old: StatusBarNotification) = count()
    override fun onListenerDisconnected() { waiting = null }

    private fun count() {
        val real = activeNotifications.orEmpty().filter { it.isClearable && it.notification.flags and Notification.FLAG_GROUP_SUMMARY == 0 }
        val now = real.groupingBy { it.packageName }.eachCount()
        if (now == waiting) return
        waiting = now
        changed?.invoke()
    }

    companion object {
        /** Null until the person allows it. */
        @Volatile var waiting: Map<String, Int>? = null
            private set
        @Volatile var changed: (() -> Unit)? = null
    }
}
