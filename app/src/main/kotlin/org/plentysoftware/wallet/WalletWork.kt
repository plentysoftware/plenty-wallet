package org.plentysoftware.wallet

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit

/**
 * Every few hours: reminders (a pass on the day, a card about to run out), and updated passes from the airline or
 * venue when you've allowed it (a new gate, a new time).
 */
class WalletWork(context: Context, params: WorkerParameters) : Worker(context, params) {
    override fun doWork(): Result {
        try {
            remind(applicationContext)
        } catch (_: Exception) {
        }
        try {
            PassUpdates.updateAll(applicationContext, quiet = false)
        } catch (_: Exception) {
        }
        return Result.success()
    }

    companion object {
        fun schedule(context: Context) {
            val req = PeriodicWorkRequestBuilder<WalletWork>(3, TimeUnit.HOURS).build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork("wallet", ExistingPeriodicWorkPolicy.KEEP, req)
        }

        private const val CHANNEL = "wallet_reminders"

        fun canNotify(context: Context) = Build.VERSION.SDK_INT < 33 ||
            context.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

        fun notify(context: Context, key: String, title: String, text: String, item: WalletItem) {
            if (!canNotify(context)) return
            val nm = context.getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(NotificationChannel(CHANNEL, context.getString(R.string.w_reminders), NotificationManager.IMPORTANCE_DEFAULT))
            val open = PendingIntent.getActivity(context, key.hashCode(), CardActivity.intent(context, item.id), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            nm.notify(key.hashCode(), NotificationCompat.Builder(context, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setContentText(text)
                .setColor(item.colour)
                .setContentIntent(open)
                .setAutoCancel(true)
                .build())
        }

        fun remind(context: Context) {
            val prefs = WalletPrefs(context)
            val now = System.currentTimeMillis()
            val day = 24 * 60 * 60 * 1000L
            WalletStore.get(context).all().filter { !it.archived }.forEach { i ->
                // a pass today: once, from four hours before
                val at = i.whenAt
                if (prefs.passReminders && at != null && at > now && at - now < 4 * 60 * 60 * 1000L) {
                    val key = "pass-${i.id}-$at"
                    if (!prefs.reminded(key)) {
                        prefs.setReminded(key)
                        val time = android.text.format.DateFormat.getTimeFormat(context).format(java.util.Date(at))
                        notify(context, key, i.name, context.getString(R.string.w_remind_pass, time, i.where).trim().trimEnd('·').trim(), i)
                    }
                }
                // a card or ID about to run out
                val ex = i.expiry
                if (prefs.expiryDays > 0 && ex != null && ex > now && ex - now < prefs.expiryDays * day) {
                    val key = "expiry-${i.id}-$ex"
                    if (!prefs.reminded(key)) {
                        prefs.setReminded(key)
                        val date = android.text.format.DateFormat.getMediumDateFormat(context).format(java.util.Date(ex))
                        notify(context, key, i.name, context.getString(R.string.w_remind_expiry, date), i)
                    }
                }
            }
        }
    }
}

/** Fetching a newer copy of a pass from whoever issued it (Apple's web service for passes). */
object PassUpdates {
    /** Checks every pass that can be updated. Returns how many changed. */
    fun updateAll(context: Context, quiet: Boolean): Int {
        val mode = WalletPrefs(context).passUpdates
        if (mode == "off") return 0
        if (mode == "wifi" && !onWifi(context)) return 0
        var changed = 0
        WalletStore.get(context).all().filter { it.pass.isNotEmpty() && it.isMine && !it.archived }.forEach { i ->
            // passes long gone aren't checked any more
            if ((i.whenAt ?: Long.MAX_VALUE) < System.currentTimeMillis() - 2 * 24 * 60 * 60 * 1000L) return@forEach
            try {
                if (update(context, i) == Outcome.UPDATED) {
                    changed++
                    if (!quiet) WalletWork.notify(context, "updated-${i.id}-${System.currentTimeMillis() / 60000}", i.name, context.getString(R.string.w_pass_updated), i)
                }
            } catch (_: Exception) {
            }
        }
        return changed
    }

    enum class Outcome { UPDATED, SAME, CANT }

    /** Asks the issuer for a newer copy of this pass, and swaps it in if there is one. */
    fun update(context: Context, item: WalletItem): Outcome {
        val store = WalletStore.get(context)
        val bytes = store.file(item.pass)?.readBytes() ?: return Outcome.CANT
        val p = PkPass.parse(bytes)
        if (!p.canUpdate) return Outcome.CANT
        val url = URL("${p.webService}/v1/passes/${enc(p.typeId)}/${enc(p.serial)}")
        var conn = url.openConnection() as HttpURLConnection
        conn.connectTimeout = 15_000
        conn.readTimeout = 20_000
        conn.instanceFollowRedirects = false
        conn.setRequestProperty("Authorization", "ApplePass ${p.authToken}")
        store.file(item.pass)?.lastModified()?.let { conn.ifModifiedSince = it }
        var code = conn.responseCode
        // issuers often send the pass from storage elsewhere, which refuses the pass's own sign-in
        var hops = 0
        while (code in 301..308 && hops < 3) {
            val next = conn.getHeaderField("Location") ?: break
            conn.disconnect()
            val to = URL(url, next)
            // only ever over an encrypted link: a plain http address could hand back a changed pass
            if (!to.protocol.equals("https", true)) return Outcome.CANT
            conn = to.openConnection() as HttpURLConnection
            conn.connectTimeout = 15_000
            conn.readTimeout = 20_000
            conn.instanceFollowRedirects = false
            code = conn.responseCode
            hops++
        }
        try {
            if (code == 304) return Outcome.SAME
            if (code != 200) return Outcome.CANT
            // a pass is small: no more than this is read, whatever the server sends
            val fresh = conn.inputStream.use { org.plentysoftware.share.PlentyFiles.readLimited(it, 20L * 1024 * 1024) }
            if (fresh.contentEquals(bytes)) return Outcome.SAME
            val np = PkPass.parse(fresh)
            // the same pass, newer: never a different one swapped in
            if (np.typeId != p.typeId || np.serial != p.serial) return Outcome.CANT
            val name = store.saveFile(item.id, "pass", fresh)
            val now = store.get(item.id) ?: return Outcome.CANT
            val made = PkPass.toItem(np, name)
            store.put(now.copy(pass = name, passHash = "", number = made.number, format = made.format, shown = made.shown,
                whenAt = made.whenAt ?: now.whenAt, where = made.where.ifEmpty { now.where }, expiry = made.expiry ?: now.expiry,
                colour = made.colour))
            store.dropFile(item.pass)
            return Outcome.UPDATED
        } finally {
            conn.disconnect()
        }
    }

    private fun enc(s: String) = java.net.URLEncoder.encode(s, "UTF-8").replace("+", "%20")

    private fun onWifi(context: Context): Boolean {
        val cm = context.getSystemService(android.net.ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }
}
