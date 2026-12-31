package org.typeless.controls

import android.Manifest
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.inputmethodservice.InputMethodService
import android.os.SystemClock
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.inputmethod.EditorInfo
import android.widget.Chronometer
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import kotlin.math.roundToInt
import kotlin.math.sqrt

/**
 * Attach above the keys inside the current IME's input view. All calls use the
 * main thread. Capture implementations must close the mic on stop and cancel.
 */
class DictationStrip(private val ime: InputMethodService, private val audio: Capture) :
    LinearLayout(ime) {
    interface Capture {
        fun start(events: Events)
        fun stop()
        fun cancel()
    }

    interface Events {
        fun listening()
        fun peak(amplitude: Float)
        fun result(text: String)
        fun error(action: String)
    }

    private val label = TextView(ime)
    private val clock = Chronometer(ime)
    private val level = ProgressBar(ime, null, android.R.attr.progressBarStyleHorizontal)
    private val mic = ImageButton(ime)
    private var generation = 0L
    private var active = false
    private var finishing = false

    init {
        gravity = Gravity.CENTER_VERTICAL
        orientation = HORIZONTAL
        val unit = (resources.displayMetrics.density * 8).roundToInt()
        setPadding(2 * unit, unit, unit, unit)
        background = GradientDrawable().apply {
            cornerRadius = 4f * unit
            setColor(Color.rgb(17, 41, 37))
        }
        label.setTextColor(Color.WHITE)
        label.accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        clock.setTextColor(Color.WHITE)
        mic.background = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setColor(Color.rgb(162, 242, 196))
        }
        mic.setColorFilter(Color.rgb(17, 41, 37))
        mic.setOnClickListener { toggle() }
        addView(label, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
        addView(level, 8 * unit, 3 * unit)
        addView(clock, 7 * unit, 4 * unit)
        addView(mic, 6 * unit, 6 * unit)
        idle("Dictate")
    }

    private fun allowed(info: EditorInfo?): Boolean {
        val type = info?.inputType ?: return false
        val variation = type and InputType.TYPE_MASK_VARIATION
        return when (type and InputType.TYPE_MASK_CLASS) {
            InputType.TYPE_CLASS_TEXT -> variation !in setOf(
                InputType.TYPE_TEXT_VARIATION_PASSWORD,
                InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD,
                InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
            )
            InputType.TYPE_CLASS_NUMBER -> variation != InputType.TYPE_NUMBER_VARIATION_PASSWORD
            InputType.TYPE_CLASS_DATETIME, InputType.TYPE_CLASS_PHONE -> true
            else -> false
        }
    }

    private fun idle(message: String) {
        generation++
        active = false
        finishing = false
        label.text = message
        level.visibility = GONE
        level.progress = 0
        clock.stop()
        clock.visibility = GONE
        mic.isEnabled = true
        mic.contentDescription = "Dictate"
        mic.setImageResource(android.R.drawable.ic_btn_speak_now)
    }

    // Call on every input restart, editor change, window hide and caret change.
    fun invalidateTarget() {
        val cancel = active
        idle("Dictate")
        if (cancel) audio.cancel()
    }

    override fun onDetachedFromWindow() {
        invalidateTarget()
        super.onDetachedFromWindow()
    }

    private fun toggle() {
        if (finishing) return
        if (active) {
            finishing = true
            clock.stop()
            level.visibility = GONE
            label.text = "Transcribing…"
            mic.isEnabled = false
            audio.stop()
            return
        }
        val editor = ime.currentInputEditorInfo
        val connection = ime.currentInputConnection
        if (!isShown || !allowed(editor) || connection == null) {
            idle("Choose a regular text field")
            return
        }
        if (ime.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            idle("Allow microphone access in Typeless")
            return
        }
        val token = ++generation
        active = true
        label.text = "Opening microphone…"
        mic.contentDescription = "Stop recording"
        mic.setImageResource(android.R.drawable.ic_media_pause)
        audio.start(object : Events {
            private fun current() = generation == token && active

            override fun listening() {
                if (!current() || finishing) return
                clock.base = SystemClock.elapsedRealtime()
                clock.visibility = VISIBLE
                level.visibility = VISIBLE
                clock.start()
                label.text = "Listening"
            }

            override fun peak(amplitude: Float) {
                if (current() && !finishing && amplitude.isFinite()) {
                    level.progress = (100 * sqrt(amplitude.coerceIn(0f, 1f))).roundToInt()
                }
            }

            override fun result(text: String) {
                if (!current()) return
                val valid = isShown && ime.currentInputConnection === connection &&
                    ime.currentInputEditorInfo === editor && allowed(ime.currentInputEditorInfo)
                idle("Dictate")
                if (!valid) label.text = "Field changed. Try again."
                else if (text.isBlank()) label.text = "No speech. Try again."
                else if (!connection.commitText(text, 1)) label.text = "Input rejected. Try another field."
            }

            override fun error(action: String) {
                if (current()) idle(action)
            }
        })
    }
}
