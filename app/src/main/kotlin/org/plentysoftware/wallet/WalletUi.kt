package org.plentysoftware.wallet

import android.app.Activity
import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.activities.BaseSimpleActivity
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor

abstract class WalletBaseActivity : BaseSimpleActivity() {
    override fun getAppIconIDs() = arrayListOf(R.mipmap.ic_launcher)
    override fun getAppLauncherName() = getString(R.string.app_launcher_name)
    override fun getRepositoryName() = null

    val page get() = getProperBackgroundColor()
    val ink get() = getProperTextColor()
    val muted get() = PlentyTheme.mix(ink, page, 0.4f)
    val card get() = PlentyUi.cardColor(this)
    val accent get() = PlentyTheme.buttonColor(this)
    val bar get() = PlentyTheme.shownBarColor(this)
    val textAccent get() = PlentyTheme.textAccent(this)
    val soft get() = PlentyTheme.mix(card, bar, if (PlentyTheme.isDark(this)) 0.30f else 0.14f)
    val softInk get() = PlentyTheme.readableAccent(bar, soft, true)
    fun dp(v: Int) = PlentyUi.dp(this, v)

    fun ripple(color: Int, radius: Int, stroke: Int = 0) = RippleDrawable(
        ColorStateList.valueOf(PlentyTheme.mix(color, if (PlentyTheme.luminance(color) > 0.5) 0xFF000000.toInt() else 0xFFFFFFFF.toInt(), 0.16f)),
        PlentyUi.rounded(this, color, radius, stroke = stroke.takeIf { it != 0 } ?: if (PlentyTheme.isSimple(this) || PlentyTheme.highContrast(this)) muted else 0), null,
    )

    fun text(value: CharSequence, scale: Float = 1f, color: Int = ink, bold: Boolean = false) = PlentyUi.text(this, value, scale, color, bold)

    fun chip(label: String, on: Boolean, onClick: () -> Unit) = TextView(this).apply {
        text = label
        textSize = 14f
        setTypeface(typeface, if (on) Typeface.BOLD else Typeface.NORMAL)
        gravity = Gravity.CENTER
        val bg = if (on) bar else soft
        setTextColor(if (on) PlentyTheme.onColor(bg) else softInk)
        background = ripple(bg, 18)
        minHeight = dp(48)
        setPadding(dp(16), 0, dp(16), 0)
        isClickable = true
        contentDescription = label
        // screen readers say which one is picked
        isSelected = on
        if (on) androidx.core.view.ViewCompat.setStateDescription(this, getString(org.fossify.commons.R.string.plenty_selected))
        setOnClickListener { onClick() }
    }

    /** A rounded white-ish card holding [content]. */
    fun panel(radius: Int = 22) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = PlentyUi.rounded(this@WalletBaseActivity, card, radius, stroke = if (PlentyTheme.isSimple(this@WalletBaseActivity) || PlentyTheme.highContrast(this@WalletBaseActivity)) muted else 0)
    }

    fun label(t: String) = text(t, 0.82f, textAccent, bold = true).apply { setPadding(dp(4), dp(16), 0, dp(8)) }

    fun icon(res: Int, tint: Int, sizeDp: Int = 24, description: String? = null) = ImageView(this).apply {
        setImageResource(res)
        imageTintList = ColorStateList.valueOf(tint)
        scaleType = ImageView.ScaleType.CENTER_INSIDE
        if (description == null) importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO else contentDescription = description
        layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
    }

    /** A wide, filled button (the main action, in the accent colour like every Plenty app's buttons) or a soft one. */
    fun button(label: String, iconRes: Int?, filled: Boolean, onClick: () -> Unit): View {
        val bg = if (filled) accent else soft
        val fg = if (filled) PlentyTheme.onColor(bg) else softInk
        return LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            background = ripple(bg, 18)
            minimumHeight = dp(52)
            setPadding(dp(14), 0, dp(14), 0)
            isClickable = true
            contentDescription = label
            setOnClickListener { onClick() }
            iconRes?.let { addView(icon(it, fg, 20), LinearLayout.LayoutParams(dp(20), dp(20)).apply { marginEnd = dp(8) }) }
            addView(text(label, 0.95f, fg, bold = true).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END })
        }
    }

    fun lp(w: Int = ViewGroup.LayoutParams.MATCH_PARENT, h: Int = ViewGroup.LayoutParams.WRAP_CONTENT, weight: Float = 0f, top: Int = 0) =
        LinearLayout.LayoutParams(w, h, weight).apply { topMargin = top }
}

/** Drawing a wallet card's face: its colour, a tile with its picture or initials, its name and a line under it. */
object CardFace {
    /** Text that reads on the card's colour. */
    fun on(colour: Int) = PlentyTheme.onColor(colour)

    fun initials(name: String): String {
        val words = name.trim().split(Regex("\\s+")).filter { it.isNotEmpty() && it[0].isLetterOrDigit() }
        return when {
            words.isEmpty() -> "•"
            words.size == 1 -> words[0].take(2)
            else -> "${words[0][0]}${words[1][0]}"
        }.uppercase()
    }

    /** The pass's logo, if it has one (cached for the list). */
    private val logos = android.util.LruCache<String, Bitmap>(200)

    fun logo(context: Context, item: WalletItem): Bitmap? {
        if (item.pass.isEmpty()) return null
        logos.get(item.pass)?.let { return it }
        return try {
            val bytes = WalletStore.get(context).file(item.pass)?.readBytes() ?: return null
            val img = PkPass.parse(bytes).images.let { it["logo"] ?: it["icon"] } ?: return null
            // a logo is shown small: a huge picture in a pass is shrunk as it's read, never unpacked whole
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(img, 0, img.size, bounds)
            var sample = 1
            while (maxOf(bounds.outWidth, bounds.outHeight) / sample > 320) sample *= 2
            BitmapFactory.decodeByteArray(img, 0, img.size, BitmapFactory.Options().apply { inSampleSize = sample })?.also { logos.put(item.pass, it) }
        } catch (_: Exception) {
            null
        }
    }

    /** The small tile on a card: the pass's logo, a lock for an ID card, or the card's initials. */
    fun tile(a: WalletBaseActivity, item: WalletItem, sizeDp: Int = 36): View {
        val fg = on(item.colour)
        val box = FrameLayout(a).apply {
            background = PlentyUi.rounded(a, (fg and 0x00FFFFFF) or 0x38000000, 11)
            layoutParams = LinearLayout.LayoutParams(a.dp(sizeDp), a.dp(sizeDp))
        }
        fun showLogo(logo: Bitmap) {
            box.removeAllViews()
            box.addView(ImageView(a).apply {
                setImageBitmap(logo)
                scaleType = ImageView.ScaleType.FIT_CENTER
                setPadding(a.dp(4), a.dp(4), a.dp(4), a.dp(4))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        }
        val cached = if (item.pass.isEmpty()) null else logos.get(item.pass)
        when {
            cached != null -> showLogo(cached)
            item.isId -> box.addView(a.icon(R.drawable.w_ic_lock, fg, sizeDp / 2), FrameLayout.LayoutParams(a.dp(sizeDp / 2), a.dp(sizeDp / 2), Gravity.CENTER))
            else -> box.addView(TextView(a).apply {
                text = initials(item.name)
                setTextColor(fg)
                textSize = (sizeDp * 0.38f)
                setTypeface(typeface, Typeface.BOLD)
                gravity = Gravity.CENTER
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        }
        // a pass's logo is inside its .pkpass: unpacked away from the screen (hundreds of passes would hold the list
        // up), then swapped in for the initials
        if (cached == null && item.pass.isNotEmpty() && !item.isId) {
            org.fossify.commons.helpers.ensureBackgroundThread {
                val logo = logo(a, item) ?: return@ensureBackgroundThread
                a.runOnUiThread { if (!a.isDestroyed) showLogo(logo) }
            }
        }
        return box
    }

    /** A short line about the card: its balance, when a pass is, or what kind it is. */
    fun subtitle(context: Context, item: WalletItem): String = when {
        item.isId -> context.getString(if (WalletPrefs(context).lockIds) R.string.w_locked else R.string.w_kind_id)
        item.whenAt != null && item.isPass -> whenText(context, item.whenAt)
        item.balance.isNotEmpty() -> balanceText(item)
        item.group.isNotEmpty() -> item.group
        else -> WalletStore.kindName(context, item)
    }

    fun balanceText(item: WalletItem): String {
        val unit = item.unit
        return when {
            unit.isEmpty() -> item.balance
            unit.equals("points", true) || unit.equals("pts", true) -> "${item.balance} pts"
            unit.length == 3 && unit.all { it.isUpperCase() } -> try {
                java.text.NumberFormat.getCurrencyInstance().apply { currency = java.util.Currency.getInstance(unit) }.format(item.balance.replace(",", "").toDouble())
            } catch (_: Exception) {
                "${item.balance} $unit"
            }
            else -> "${item.balance} $unit"
        }
    }

    /** "Today 7:05 pm", "Tomorrow 7:05 am", "Fri 5 Dec, 7:05 am" (12- or 24-hour as set in Format). */
    fun whenText(context: Context, at: Long): String {
        val time = WalletFormat.time(context, at)
        val days = dayDiff(at)
        return when (days) {
            0 -> context.getString(R.string.w_today_at, time)
            1 -> context.getString(R.string.w_tomorrow_at, time)
            else -> android.text.format.DateUtils.formatDateTime(context, at, android.text.format.DateUtils.FORMAT_SHOW_DATE or android.text.format.DateUtils.FORMAT_SHOW_WEEKDAY or
                android.text.format.DateUtils.FORMAT_ABBREV_ALL) + ", " + time
        }
    }

    fun dayDiff(at: Long): Int {
        val zone = java.time.ZoneId.systemDefault()
        val then = java.time.Instant.ofEpochMilli(at).atZone(zone).toLocalDate()
        return java.time.temporal.ChronoUnit.DAYS.between(java.time.LocalDate.now(zone), then).toInt()
    }

    fun date(context: Context, at: Long): String = WalletFormat.date(context, at)
}

/** Dates, times and money the way Settings > Format says (each defaults from the region, and can be changed there). */
object WalletFormat {
    fun date(context: Context, at: Long): String = try {
        java.text.SimpleDateFormat(org.plentysoftware.theme.PlentyRegion.dateFormat(context), java.util.Locale.getDefault()).format(java.util.Date(at))
    } catch (_: Exception) {
        android.text.format.DateFormat.getMediumDateFormat(context).format(java.util.Date(at))
    }

    fun time(context: Context, at: Long): String =
        java.text.SimpleDateFormat(if (org.plentysoftware.theme.PlentyRegion.use24Hour(context)) "HH:mm" else "h:mm a", java.util.Locale.getDefault()).format(java.util.Date(at))

    /** A whole amount in the money chosen in Format ("$10"). */
    fun money(context: Context, amount: Int): String =
        java.text.NumberFormat.getCurrencyInstance().apply { currency = org.plentysoftware.theme.PlentyRegion.currency(context); maximumFractionDigits = 0 }.format(amount)

    /** The money a new gift card's balance is in: the one chosen in Format, or the region's. */
    fun currencyCode(context: Context): String = org.plentysoftware.theme.PlentyRegion.currencyCode(context)
}

/** Opening a card's screen, and the home-screen shortcuts to your most used cards. */
object Shortcuts {
    fun update(context: Context) {
        try {
            // the card you need right now first (a pass today), then your most used
            val all = WalletStore.get(context).all().filter { !it.archived && !it.isId }
            val first = QuickCard.pick(all)
            val top = (listOfNotNull(first) + all.filter { it.id != first?.id }).take(4)
            val list = top.mapIndexed { i, item -> build(context, item).setRank(i).build() }
            androidx.core.content.pm.ShortcutManagerCompat.setDynamicShortcuts(context, list)
        } catch (_: Exception) {
        }
    }

    private fun build(context: Context, item: WalletItem) = androidx.core.content.pm.ShortcutInfoCompat.Builder(context, "card-${item.id}")
        .setShortLabel(item.name.take(24))
        .setLongLabel(item.name)
        .setIcon(androidx.core.graphics.drawable.IconCompat.createWithBitmap(iconBitmap(context, item)))
        .setIntent(CardActivity.intent(context, item.id).setAction(android.content.Intent.ACTION_VIEW))

    fun pin(activity: Activity, item: WalletItem): Boolean = try {
        androidx.core.content.pm.ShortcutManagerCompat.requestPinShortcut(activity, build(activity, item).build(), null)
    } catch (_: Exception) {
        false
    }

    /** A round icon in the card's colour with its initials. */
    private fun iconBitmap(context: Context, item: WalletItem): Bitmap {
        val size = (108 * context.resources.displayMetrics.density).toInt().coerceAtMost(324)
        val b = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
        val c = android.graphics.Canvas(b)
        val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        p.color = item.colour or 0xFF000000.toInt()
        c.drawCircle(size / 2f, size / 2f, size / 2f, p)
        p.color = CardFace.on(item.colour)
        p.textSize = size * 0.34f
        p.typeface = Typeface.DEFAULT_BOLD
        p.textAlign = android.graphics.Paint.Align.CENTER
        val t = CardFace.initials(item.name)
        c.drawText(t, size / 2f, size / 2f - (p.descent() + p.ascent()) / 2, p)
        return b
    }
}
