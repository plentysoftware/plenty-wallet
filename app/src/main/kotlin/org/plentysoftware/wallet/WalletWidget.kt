package org.plentysoftware.wallet

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.view.View
import android.widget.RemoteViews

/** Your four most used cards on the home screen: tap one to show it. */
class WalletWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { manager.updateAppWidget(it, views(context)) }
    }

    companion object {
        private val SLOTS = listOf(
            Triple(R.id.slot1, R.id.slot1_bg, R.id.slot1_name),
            Triple(R.id.slot2, R.id.slot2_bg, R.id.slot2_name),
            Triple(R.id.slot3, R.id.slot3_bg, R.id.slot3_name),
            Triple(R.id.slot4, R.id.slot4_bg, R.id.slot4_name),
        )

        fun views(context: Context): RemoteViews {
            val v = RemoteViews(context.packageName, R.layout.wallet_widget)
            val cards = WalletStore.get(context).all().filter { !it.archived && !it.isId }.take(4)
            SLOTS.forEachIndexed { n, (slot, bg, name) ->
                val c = cards.getOrNull(n)
                if (c == null) {
                    v.setViewVisibility(slot, View.INVISIBLE)
                } else {
                    v.setViewVisibility(slot, View.VISIBLE)
                    v.setInt(bg, "setColorFilter", c.colour or 0xFF000000.toInt())
                    v.setTextViewText(name, c.name)
                    v.setTextColor(name, CardFace.on(c.colour))
                    v.setContentDescription(slot, c.name)
                    val open = PendingIntent.getActivity(context, c.id.hashCode(), CardActivity.intent(context, c.id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
                    v.setOnClickPendingIntent(slot, open)
                }
            }
            v.setViewVisibility(R.id.widget_empty, if (cards.isEmpty()) View.VISIBLE else View.GONE)
            val home = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
            v.setOnClickPendingIntent(R.id.widget_title, home)
            v.setOnClickPendingIntent(R.id.widget_empty, home)
            return v
        }

        fun refresh(context: Context) {
            try {
                val m = AppWidgetManager.getInstance(context)
                val ids = m.getAppWidgetIds(ComponentName(context, WalletWidget::class.java))
                if (ids.isNotEmpty()) m.updateAppWidget(ids, views(context))
            } catch (_: Exception) {
            }
        }
    }
}
