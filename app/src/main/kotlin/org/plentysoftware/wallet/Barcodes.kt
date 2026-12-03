package org.plentysoftware.wallet

import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.EncodeHintType
import com.google.zxing.LuminanceSource
import com.google.zxing.MultiFormatReader
import com.google.zxing.MultiFormatWriter
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.Result
import com.google.zxing.common.BitMatrix
import com.google.zxing.common.GlobalHistogramBinarizer
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.multi.GenericMultipleBarcodeReader

/** The barcodes Plenty Wallet reads and shows (all ZXing does), with plain names. */
object Barcodes {
    /** Format name to what people call it, in the order the picker shows them. */
    val FORMATS = linkedMapOf(
        "QR_CODE" to "QR code",
        "CODE_128" to "Code 128",
        "EAN_13" to "EAN-13",
        "PDF_417" to "PDF417",
        "AZTEC" to "Aztec",
        "DATA_MATRIX" to "Data Matrix",
        "CODE_39" to "Code 39",
        "CODE_93" to "Code 93",
        "EAN_8" to "EAN-8",
        "UPC_A" to "UPC-A",
        "UPC_E" to "UPC-E",
        "ITF" to "ITF",
        "CODABAR" to "Codabar",
        WalletItem.NO_BARCODE to "No barcode, just the number",
    )

    val TWO_D = setOf("QR_CODE", "PDF_417", "AZTEC", "DATA_MATRIX")
    /** PDF417 is wide and short; the square ones are square. */
    fun isSquare(format: String) = format == "QR_CODE" || format == "AZTEC" || format == "DATA_MATRIX"

    fun label(format: String) = FORMATS[format] ?: format

    /** Any spelling of a format (ZXing's, Apple's PKBarcodeFormat, Catima's) to ZXing's name, or [WalletItem.NO_BARCODE]. */
    fun normalise(name: String): String {
        val n = name.trim()
        if (n in FORMATS) return n
        val key = n.removePrefix("PKBarcodeFormat").uppercase().replace("-", "").replace("_", "").replace(" ", "")
        return when (key) {
            "QR", "QRCODE" -> "QR_CODE"
            "PDF417" -> "PDF_417"
            "AZTEC" -> "AZTEC"
            "DATAMATRIX" -> "DATA_MATRIX"
            "CODE128" -> "CODE_128"
            "CODE39" -> "CODE_39"
            "CODE93" -> "CODE_93"
            "EAN13" -> "EAN_13"
            "EAN8" -> "EAN_8"
            "UPCA" -> "UPC_A"
            "UPCE" -> "UPC_E"
            "ITF", "I2OF5", "ITF14" -> "ITF"
            "CODABAR" -> "CODABAR"
            else -> WalletItem.NO_BARCODE
        }
    }

    /** An EAN/UPC's last digit checks the others. */
    fun eanCheckOk(digits: String): Boolean {
        if (digits.isEmpty() || !digits.all { it.isDigit() }) return false
        val body = digits.dropLast(1).reversed()
        val sum = body.mapIndexed { i, c -> (c - '0') * if (i % 2 == 0) 3 else 1 }.sum()
        return (10 - sum % 10) % 10 == digits.last() - '0'
    }

    /** The likeliest barcode for a number someone typed in. */
    fun guess(number: String): String {
        val n = number.trim()
        return when {
            n.isEmpty() -> WalletItem.NO_BARCODE
            n.length == 13 && eanCheckOk(n) -> "EAN_13"
            n.length == 8 && eanCheckOk(n) -> "EAN_8"
            n.length == 12 && eanCheckOk(n) -> "UPC_A"
            n.length > 40 || n.any { it.code > 127 } -> "QR_CODE"
            n.all { it.code in 32..126 } -> "CODE_128"
            else -> "QR_CODE"
        }
    }

    /** Can [number] be drawn as [format]? (EAN needs its digits, Code 39 its characters...) */
    fun canDraw(number: String, format: String): Boolean = try {
        encode(number, format, 400, 200) != null
    } catch (_: Exception) {
        false
    }

    /**
     * The barcode as dots, at about [width]×[height] (square codes use the smaller side). Null for
     * [WalletItem.NO_BARCODE]. Throws if the number can't be drawn this way.
     */
    fun encode(number: String, format: String, width: Int, height: Int): BitMatrix? {
        if (format == WalletItem.NO_BARCODE || number.isEmpty()) return null
        val f = BarcodeFormat.valueOf(format)
        val hints = HashMap<EncodeHintType, Any>()
        hints[EncodeHintType.MARGIN] = if (format in TWO_D) 1 else 8
        if (number.any { it.code > 127 }) hints[EncodeHintType.CHARACTER_SET] = "UTF-8"
        val (w, h) = when {
            isSquare(format) -> minOf(width, height).let { it to it }
            format == "PDF_417" -> width to (width / 3)
            else -> width to height
        }
        return MultiFormatWriter().encode(number, f, w, h, hints)
    }

    data class Found(val text: String, val format: String)

    /**
     * Finds barcodes in a picture (a photo of a card, a screenshot, a page of a PDF ticket), given as ARGB pixels.
     * Tries hard: both ways of telling dark from light, and the picture turned light-on-dark.
     */
    fun find(pixels: IntArray, width: Int, height: Int): List<Found> {
        val source = RGBLuminanceSource(width, height, pixels)
        val hints = mapOf(
            DecodeHintType.TRY_HARDER to true,
            DecodeHintType.RETURN_CODABAR_START_END to true,
            DecodeHintType.POSSIBLE_FORMATS to BarcodeFormat.entries.filter { it.name in FORMATS },
        )
        val sources: List<LuminanceSource> = listOf(source, source.invert())
        for (s in sources) {
            for (binarizer in listOf(HybridBinarizer(s), GlobalHistogramBinarizer(s))) {
                val found = try {
                    GenericMultipleBarcodeReader(MultiFormatReader()).decodeMultiple(BinaryBitmap(binarizer), hints).toList()
                } catch (_: Exception) {
                    emptyList<Result>()
                }
                if (found.isNotEmpty()) {
                    return found.map { Found(it.text, it.barcodeFormat.name) }
                        .distinct()
                        // the 2D code on a ticket first, then the longest
                        .sortedWith(compareByDescending<Found> { it.format in TWO_D }.thenByDescending { it.text.length })
                }
            }
        }
        return emptyList()
    }
}
