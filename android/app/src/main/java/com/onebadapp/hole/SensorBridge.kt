package com.onebadapp.hole

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Build
import android.os.SystemClock
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.webkit.JavascriptInterface
import android.webkit.WebView

class SensorBridge(
    private val context: Context,
    private val webView: WebView,
) : SensorEventListener {

    private val sensorManager = context.getSystemService(Context.SENSOR_SERVICE) as SensorManager
    private val accelerometer: Sensor? = sensorManager.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)

    private val batch = ArrayList<Double>(64)
    private var lastFlushMs = 0L
    private var sampleCountWindow = 0
    private var rateWindowStartMs = 0L
    @Volatile
    private var measuredRateHz = 0

    fun start() {
        val sensor = accelerometer ?: return
        lastFlushMs = SystemClock.elapsedRealtime()
        rateWindowStartMs = lastFlushMs
        sampleCountWindow = 0
        sensorManager.registerListener(this, sensor, SensorManager.SENSOR_DELAY_FASTEST)
    }

    fun stop() {
        sensorManager.unregisterListener(this)
        synchronized(batch) {
            batch.clear()
        }
    }

    override fun onSensorChanged(event: SensorEvent) {
        if (event.sensor.type != Sensor.TYPE_ACCELEROMETER) return
        val tMs = event.timestamp / 1_000_000.0
        val ax = event.values[0].toDouble()
        val ay = event.values[1].toDouble()
        val az = event.values[2].toDouble()

        val nowMs = SystemClock.elapsedRealtime()
        sampleCountWindow += 1
        val elapsedWindow = nowMs - rateWindowStartMs
        if (elapsedWindow >= 1000L) {
            measuredRateHz = ((sampleCountWindow * 1000L) / elapsedWindow).toInt()
            sampleCountWindow = 0
            rateWindowStartMs = nowMs
        }

        val payload: String? = synchronized(batch) {
            batch.add(tMs)
            batch.add(ax)
            batch.add(ay)
            batch.add(az)
            if (nowMs - lastFlushMs >= 16L || batch.size >= 48) {
                lastFlushMs = nowMs
                val joined = batch.joinToString(separator = ",")
                batch.clear()
                joined
            } else {
                null
            }
        }

        if (payload != null) {
            val js = "window.__onNativeAccelBatch&&window.__onNativeAccelBatch([$payload]);"
            webView.post { webView.evaluateJavascript(js, null) }
        }
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit

    @JavascriptInterface
    fun isNativeAndroid(): Boolean = true

    @JavascriptInterface
    fun getSensorRateHz(): Int = measuredRateHz

    @JavascriptInterface
    fun vibrateImpact() {
        val vibrator: Vibrator? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val mgr = context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as VibratorManager
            mgr.defaultVibrator
        } else {
            @Suppress("DEPRECATION")
            context.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator
        }
        vibrator?.vibrate(VibrationEffect.createOneShot(28L, VibrationEffect.DEFAULT_AMPLITUDE))
    }
}
