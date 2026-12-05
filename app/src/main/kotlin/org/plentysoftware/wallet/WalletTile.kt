package org.plentysoftware.wallet

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** The one card you most likely want right now, for the Quick Settings tile and the top shortcut. */
object QuickCard {
    /** A pass from six hours ago to a day ahead (the soonest), else your first starred card, else your most used. */
    fun pick(items: List<WalletItem>, now: Long = System.currentTimeMillis()): WalletItem? {
        val live = items.filter { !it.archived && !it.isId }
        live.filter { it.whenAt != null && it.whenAt > now - 6 * 3600_000L && it.whenAt < now + 24 * 3600_000L }.minByOrNull { it.whenAt!! }?.let { return it }
        // [items] come most used first, starred ones on top
        return live.firstOrNull { it.starred } ?: live.firstOrNull()
    }

    fun pick(context: Context): WalletItem? = pick(WalletStore.get(context).all())
}

/**
 * The Quick Settings tile: swipe down, tap Wallet, and the card you need is on screen (a pass on the day, otherwise
 * your starred card). With nothing to show it opens your wallet.
 */
class WalletTile : TileService() {
    override fun onStartListening() {
        super.onStartListening()
        val t = qsTile ?: return
        t.label = getString(R.string.w_tile_label)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) t.subtitle = try { QuickCard.pick(this)?.name } catch (_: Exception) { null }
        t.state = Tile.STATE_INACTIVE
        t.updateTile()
    }

    override fun onClick() {
        super.onClick()
        val card = try { QuickCard.pick(this) } catch (_: Exception) { null }
        val intent = (card?.let { CardActivity.intent(this, it.id) } ?: Intent(this, MainActivity::class.java))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        // a locked phone is unlocked first: a card never shows over the lock screen
        val go = {
            if (Build.VERSION.SDK_INT >= 34) {
                startActivityAndCollapse(PendingIntent.getActivity(this, 1, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            } else {
                @Suppress("DEPRECATION")
                startActivityAndCollapse(intent)
            }
        }
        if (isLocked) unlockAndRun { go() } else go()
    }
}
