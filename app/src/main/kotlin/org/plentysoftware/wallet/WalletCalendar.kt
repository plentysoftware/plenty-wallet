package org.plentysoftware.wallet

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.provider.CalendarContract
import androidx.appcompat.app.AlertDialog
import org.fossify.commons.extensions.toast
import org.plentysoftware.ui.showPlenty
import java.util.Calendar
import java.util.TimeZone

/**
 * Add to calendar: a pass's day and time (a flight, a game), or the day a card runs out. It goes through Android's
 * usual "add an event" chooser, which lists every calendar app on the phone (Plenty Calendar, Google Calendar,
 * Outlook...); in Plenty Calendar it lands on your Plenty Connect calendar like anything else you add there.
 */
object WalletCalendar {
    enum class What { EVENT, EXPIRY }

    /** What [i] can put in a calendar: its date and time, its expiry, both or neither. */
    fun choices(i: WalletItem): List<What> = listOfNotNull(
        What.EVENT.takeIf { i.whenAt != null },
        What.EXPIRY.takeIf { i.expiry != null },
    )

    /** How long a pass's event lasts in the calendar: passes give a start, not an end. */
    private const val EVENT_LENGTH = 2 * 60 * 60 * 1000L

    /** All-day events are given as the day's midnight in UTC (Android's calendar rule), whatever the phone's zone. */
    fun allDayStart(at: Long, zone: TimeZone = TimeZone.getDefault()): Long {
        val local = Calendar.getInstance(zone).apply { timeInMillis = at }
        return Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply {
            clear()
            set(local.get(Calendar.YEAR), local.get(Calendar.MONTH), local.get(Calendar.DAY_OF_MONTH))
        }.timeInMillis
    }

    /** The "add an event" request for [what] of [i], filled in. */
    fun intent(context: Context, i: WalletItem, what: What): Intent {
        val intent = Intent(Intent.ACTION_INSERT).setData(CalendarContract.Events.CONTENT_URI)
        when (what) {
            What.EVENT -> {
                val at = i.whenAt ?: 0L
                intent.putExtra(CalendarContract.Events.TITLE, i.name)
                    .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, at)
                    .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, at + EVENT_LENGTH)
                if (i.where.isNotBlank()) intent.putExtra(CalendarContract.Events.EVENT_LOCATION, i.where)
                intent.putExtra(CalendarContract.Events.DESCRIPTION, context.getString(R.string.w_cal_event_note))
            }
            What.EXPIRY -> {
                val day = allDayStart(i.expiry ?: 0L)
                intent.putExtra(CalendarContract.Events.TITLE, context.getString(R.string.w_cal_expiry_title, i.name))
                    .putExtra(CalendarContract.EXTRA_EVENT_ALL_DAY, true)
                    .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, day)
                    .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, day + 24 * 60 * 60 * 1000L)
                val money = i.balanceValue?.takeIf { i.isMoney && it.signum() > 0 }
                intent.putExtra(CalendarContract.Events.DESCRIPTION,
                    if (money != null) context.getString(R.string.w_cal_expiry_money, CardFace.balanceText(i)) else context.getString(R.string.w_cal_expiry_note))
            }
        }
        // nothing private goes in: never an ID card's number, never a barcode
        return intent.putExtra(CalendarContract.Events.AVAILABILITY, if (what == What.EXPIRY) CalendarContract.Events.AVAILABILITY_FREE else CalendarContract.Events.AVAILABILITY_BUSY)
    }

    /** Add to calendar: straight to the chooser, or first which date when [i] has both. */
    fun add(a: Activity, i: WalletItem) {
        val c = choices(i)
        when (c.size) {
            0 -> a.toast(R.string.w_cal_nothing)
            1 -> open(a, i, c[0])
            else -> {
                val names = c.map { a.getString(if (it == What.EVENT) R.string.w_cal_pick_event else R.string.w_cal_pick_expiry) }
                AlertDialog.Builder(a).setTitle(R.string.w_add_to_calendar).setItems(names.toTypedArray()) { _, n -> open(a, i, c[n]) }.showPlenty(a)
            }
        }
    }

    private fun open(a: Activity, i: WalletItem, what: What) {
        try {
            a.startActivity(Intent.createChooser(intent(a, i, what), a.getString(R.string.w_add_to_calendar)))
        } catch (_: Exception) {
            a.toast(R.string.w_cal_no_app)
        }
    }
}

/**
 * Update balance: two boxes, "left on the card" and "spent". Type in either and the other works itself out, so
 * nobody has to do the maths at the till.
 */
object BalanceDialog {
    fun show(a: WalletBaseActivity, i: WalletItem, done: (String) -> Unit) {
        val was = i.balanceValue ?: java.math.BigDecimal.ZERO
        val money = i.isMoney
        val box = android.widget.LinearLayout(a).apply { orientation = android.widget.LinearLayout.VERTICAL; setPadding(a.dp(22), a.dp(4), a.dp(22), 0) }
        box.addView(a.text(a.getString(R.string.w_balance_now, CardFace.balanceText(i).ifEmpty { "0" }), 0.9f, a.muted))
        fun field(hint: String) = android.widget.EditText(a).apply {
            this.hint = hint
            inputType = android.text.InputType.TYPE_CLASS_NUMBER or android.text.InputType.TYPE_NUMBER_FLAG_DECIMAL
            setTextColor(a.ink)
            setHintTextColor(a.muted)
            isSingleLine = true
            minHeight = a.dp(48)
        }
        val leftLabel = a.text(a.getString(if (money) R.string.w_balance_left else R.string.w_points_left), 0.85f, a.textAccent, bold = true).apply { setPadding(0, a.dp(14), 0, 0) }
        val left = field(a.getString(R.string.w_balance_left_hint))
        val spentLabel = a.text(a.getString(if (money) R.string.w_balance_spent else R.string.w_points_used), 0.85f, a.textAccent, bold = true).apply { setPadding(0, a.dp(10), 0, 0) }
        val spent = field(a.getString(R.string.w_balance_spent_hint))
        box.addView(leftLabel); box.addView(left); box.addView(spentLabel); box.addView(spent)
        // typing in one box fills the other; a box filled in by the app doesn't start the other one off again
        var filling = false
        fun watcher(from: android.widget.EditText, to: android.widget.EditText, calc: (java.math.BigDecimal) -> java.math.BigDecimal) = object : android.text.TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: android.text.Editable?) {
                if (filling || !from.hasFocus()) return
                filling = true
                val v = Balance.parse(s?.toString().orEmpty())
                to.setText(v?.let { Balance.write(calc(it), money) } ?: "")
                filling = false
            }
        }
        left.addTextChangedListener(watcher(left, spent) { Balance.spentFor(was, it) })
        spent.addTextChangedListener(watcher(spent, left) { Balance.leftAfter(was, it) })
        AlertDialog.Builder(a).setTitle(R.string.w_update_balance).setView(box)
            .setPositiveButton(R.string.w_save) { _, _ ->
                val v = Balance.parse(left.text.toString()) ?: Balance.parse(spent.text.toString())?.let { Balance.leftAfter(was, it) }
                if (v != null) done(Balance.write(v, money))
            }
            .setNegativeButton(android.R.string.cancel, null)
            .showPlenty(a)
        left.requestFocus()
    }
}
