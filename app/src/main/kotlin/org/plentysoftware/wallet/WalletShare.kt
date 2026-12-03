package org.plentysoftware.wallet

import android.app.Activity
import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.share.ShareSheet
import org.plentysoftware.share.Sharing

/** Where a card is kept and who it's shared with, in words and with the Share screen every Plenty app uses. */
object WalletShare {
    fun place(i: WalletItem): ShareSheet.Place = when {
        i.local -> ShareSheet.Place.DEVICE
        i.shared -> ShareSheet.Place.FAMILY
        else -> ShareSheet.Place.ACCOUNT
    }

    fun words(c: Context, i: WalletItem): String = when (place(i)) {
        ShareSheet.Place.DEVICE -> c.getString(R.string.w_phone_only)
        ShareSheet.Place.FAMILY -> Sharing.label(c, i.share)
        ShareSheet.Place.ACCOUNT -> c.getString(R.string.w_on_account)
    }

    /** Pick where it's kept (an ID card can't be shared). [done] gets the share and whether it's on this phone only. */
    fun pick(a: Activity, i: WalletItem, done: (String, Boolean) -> Unit) {
        ShareSheet.show(a, i.name, i.share, place(i), allowShare = !i.isId) { share, place ->
            done(if (i.isId) Sharing.PRIVATE else share, place == ShareSheet.Place.DEVICE)
        }
    }

    /** Yours, or someone else's that you can edit. */
    fun canEdit(c: Context, i: WalletItem) = i.isMine || Sharing.canEdit(i.share, i.owner, Connect.client(c).personId)

    /** Under someone else's card: whose it is, and whether you can change it. */
    fun theirs(c: Context, i: WalletItem): String {
        val name = if (i.owner == "household") c.getString(R.string.w_the_household) else Connect.client(c).people.toMap()[i.owner] ?: c.getString(R.string.w_someone)
        return c.getString(if (canEdit(c, i)) R.string.w_shared_by_edit else R.string.w_shared_by_view, name)
    }
}
