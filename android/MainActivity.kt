package dev.dioxus.main

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.result.ActivityResultLauncher
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.PermissionController
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.request.AggregateRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

typealias BuildConfig = app.caloriecup.mobile.BuildConfig

private const val REMINDER_CHANNEL_ID = "calorie_cup_reminders"
private const val KEYSTORE_ALIAS = "calorie_cup_byok_aes_v1"
private const val VAULT_FILENAME = "calorie_cup_keystore.enc"

class MainActivity : WryActivity() {
    private val healthPermissions: Set<String> = setOf(
        HealthPermission.getReadPermission(StepsRecord::class),
        HealthPermission.getReadPermission(DistanceRecord::class),
        HealthPermission.getReadPermission(ExerciseSessionRecord::class),
        HealthPermission.getReadPermission(ActiveCaloriesBurnedRecord::class),
    )

    private lateinit var notifPermissionLauncher: ActivityResultLauncher<String>
    private lateinit var hcPermissionLauncher: ActivityResultLauncher<Set<String>>

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        ensureNotificationChannel(this)

        notifPermissionLauncher = registerForActivityResult(
            ActivityResultContracts.RequestPermission()
        ) { _ -> }

        hcPermissionLauncher = registerForActivityResult(
            PermissionController.createRequestPermissionResultContract()
        ) { _ -> }
    }

    @Suppress("unused")
    fun bridgeSaveEncryptedSecrets(plaintextJson: String): Boolean {
        return try {
            val secretKey = getOrCreateKeystoreAesKey()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, secretKey)
            val iv = cipher.iv
            val ciphertext = cipher.doFinal(plaintextJson.toByteArray(Charsets.UTF_8))

            val combined = ByteArray(1 + iv.size + ciphertext.size)
            combined[0] = iv.size.toByte()
            System.arraycopy(iv, 0, combined, 1, iv.size)
            System.arraycopy(ciphertext, 0, combined, 1 + iv.size, ciphertext.size)

            val encoded = Base64.encodeToString(combined, Base64.NO_WRAP)
            val vaultFile = File(filesDir, VAULT_FILENAME)
            vaultFile.writeText(encoded, Charsets.UTF_8)
            true
        } catch (_: Exception) {
            false
        }
    }

    @Suppress("unused")
    fun bridgeLoadEncryptedSecrets(): String {
        return try {
            val vaultFile = File(filesDir, VAULT_FILENAME)
            if (!vaultFile.exists()) {
                return "{}"
            }
            val encoded = vaultFile.readText(Charsets.UTF_8).trim()
            if (encoded.isEmpty()) {
                return "{}"
            }
            val combined = Base64.decode(encoded, Base64.NO_WRAP)
            if (combined.size < 14) {
                return "{}"
            }
            val ivLen = combined[0].toInt() and 0xFF
            if (ivLen <= 0 || combined.size <= 1 + ivLen) {
                return "{}"
            }
            val iv = combined.copyOfRange(1, 1 + ivLen)
            val ciphertext = combined.copyOfRange(1 + ivLen, combined.size)

            val secretKey = getOrCreateKeystoreAesKey()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, secretKey, GCMParameterSpec(128, iv))
            val plaintext = cipher.doFinal(ciphertext)
            String(plaintext, Charsets.UTF_8)
        } catch (_: Exception) {
            "{}"
        }
    }

    private fun getOrCreateKeystoreAesKey(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val existing = ks.getKey(KEYSTORE_ALIAS, null) as? SecretKey
        if (existing != null) {
            return existing
        }
        val keyGenerator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(
            KEYSTORE_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        keyGenerator.init(spec)
        return keyGenerator.generateKey()
    }

    @Suppress("unused")
    fun bridgeRequestNotificationPermission(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            return true
        }
        val granted = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.POST_NOTIFICATIONS
        ) == PackageManager.PERMISSION_GRANTED
        if (!granted) {
            runOnUiThread {
                notifPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
        return granted
    }

    @Suppress("unused")
    fun bridgeScheduleRemindersJson(json: String) {
        ensureNotificationChannel(this)
        val alarmManager = getSystemService(Context.ALARM_SERVICE) as? AlarmManager ?: return
        val arr = JSONArray(json)
        for (i in 0 until arr.length()) {
            val item = arr.getJSONObject(i)
            val id = item.getInt("notification_id")
            val title = item.optString("title", "Calorie Cup")
            val body = item.optString("body", "Check in on your nutrition today.")
            val triggerAtMs = item.getLong("trigger_at_epoch_ms")

            val intent = Intent(this, ReminderReceiver::class.java).apply {
                putExtra("notification_id", id)
                putExtra("title", title)
                putExtra("body", body)
            }
            val pending = PendingIntent.getBroadcast(
                this,
                id,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )

            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && !alarmManager.canScheduleExactAlarms()) {
                    alarmManager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMs, pending)
                } else {
                    alarmManager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMs, pending)
                }
            } catch (_: SecurityException) {
                alarmManager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMs, pending)
            }
        }
    }

    @Suppress("unused")
    fun bridgeCancelReminder(notificationId: Int) {
        val alarmManager = getSystemService(Context.ALARM_SERVICE) as? AlarmManager
        val intent = Intent(this, ReminderReceiver::class.java)
        val pending = PendingIntent.getBroadcast(
            this,
            notificationId,
            intent,
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
        )
        if (pending != null) {
            alarmManager?.cancel(pending)
            pending.cancel()
        }
        NotificationManagerCompat.from(this).cancel(notificationId)
    }

    @Suppress("unused")
    fun bridgeGetHealthConnectStatusJson(): String {
        val sdkStatus = HealthConnectClient.getSdkStatus(this)
        val obj = JSONObject()
        when (sdkStatus) {
            HealthConnectClient.SDK_AVAILABLE -> {
                val granted = try {
                    val client = HealthConnectClient.getOrCreate(this)
                    runBlocking(Dispatchers.IO) {
                        client.permissionController.getGrantedPermissions().containsAll(healthPermissions)
                    }
                } catch (_: Exception) {
                    false
                }
                obj.put("availability", "available")
                obj.put("permissions_granted", granted)
                obj.put(
                    "message",
                    if (granted) "Health Connect connected." else "Health Connect available — tap Sync to grant step & walking permissions."
                )
            }
            HealthConnectClient.SDK_UNAVAILABLE_PROVIDER_UPDATE_REQUIRED -> {
                obj.put("availability", "not_installed")
                obj.put("permissions_granted", false)
                obj.put("message", "Install or update Health Connect from Play Store, or enter activity manually.")
            }
            else -> {
                obj.put("availability", "unsupported")
                obj.put("permissions_granted", false)
                obj.put("message", "Health Connect is unavailable on this device. Manual activity entry is active.")
            }
        }
        return obj.toString()
    }

    @Suppress("unused")
    fun bridgeRequestHealthConnectPermissions() {
        if (HealthConnectClient.getSdkStatus(this) == HealthConnectClient.SDK_AVAILABLE) {
            runOnUiThread {
                hcPermissionLauncher.launch(healthPermissions)
            }
        }
    }

    @Suppress("unused")
    fun bridgeReadHealthConnectActivityJson(dateStr: String): String {
        if (HealthConnectClient.getSdkStatus(this) != HealthConnectClient.SDK_AVAILABLE) {
            return "null"
        }
        return try {
            val client = HealthConnectClient.getOrCreate(this)
            runBlocking(Dispatchers.IO) {
                val granted = client.permissionController.getGrantedPermissions()
                if (!granted.containsAll(healthPermissions)) {
                    return@runBlocking "null"
                }

                val date = LocalDate.parse(dateStr)
                val zone = ZoneId.systemDefault()
                val startTime = date.atStartOfDay(zone).toInstant()
                val endOfDay = date.plusDays(1).atStartOfDay(zone).toInstant()
                val now = Instant.now()
                val endTime = if (now.isBefore(endOfDay)) now else endOfDay
                if (!endTime.isAfter(startTime)) {
                    return@runBlocking "null"
                }

                val filter = TimeRangeFilter.between(startTime, endTime)
                val agg = client.aggregate(
                    AggregateRequest(
                        metrics = setOf(
                            StepsRecord.COUNT_TOTAL,
                            DistanceRecord.DISTANCE_TOTAL,
                            ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL,
                        ),
                        timeRangeFilter = filter,
                    )
                )

                val steps = agg[StepsRecord.COUNT_TOTAL] ?: 0L
                val distanceMeters = agg[DistanceRecord.DISTANCE_TOTAL]?.inMeters ?: 0.0
                val activeKcal = agg[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.inKilocalories ?: 0.0

                val exercises = client.readRecords(
                    ReadRecordsRequest(
                        recordType = ExerciseSessionRecord::class,
                        timeRangeFilter = filter,
                    )
                )
                val exerciseMinutes = exercises.records.sumOf { rec ->
                    Duration.between(rec.startTime, rec.endTime).toMinutes().coerceAtLeast(0L)
                }

                JSONObject().apply {
                    put("date", dateStr)
                    put("steps", steps)
                    put("distance_km", distanceMeters / 1000.0)
                    put("exercise_minutes", exerciseMinutes)
                    put("active_calories_kcal", activeKcal)
                    put("permissions_granted", true)
                }.toString()
            }
        } catch (_: Exception) {
            "null"
        }
    }
}

class ReminderReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        ensureNotificationChannel(context)
        val id = intent.getIntExtra("notification_id", 1001)
        val title = intent.getStringExtra("title") ?: "Calorie Cup"
        val body = intent.getStringExtra("body") ?: "Check in on your nutrition today."

        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val contentPending = PendingIntent.getActivity(
            context,
            id,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val smallIcon = if (context.applicationInfo.icon != 0) {
            context.applicationInfo.icon
        } else {
            android.R.drawable.ic_dialog_info
        }

        val notification = NotificationCompat.Builder(context, REMINDER_CHANNEL_ID)
            .setSmallIcon(smallIcon)
            .setContentTitle(title)
            .setContentText(body)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setAutoCancel(true)
            .setContentIntent(contentPending)
            .build()

        try {
            NotificationManagerCompat.from(context).notify(id, notification)
        } catch (_: SecurityException) {
        }
    }
}

class PermissionsRationaleActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val layout = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 64, 48, 48)
        }
        val title = TextView(this).apply {
            text = "Calorie Cup & Health Connect"
            textSize = 20f
        }
        val body = TextView(this).apply {
            text = "Calorie Cup reads your daily steps, walking distance, exercise duration, and active calories from Health Connect purely locally on your device to keep your calorie deficit and walking goals accurate without double-counting."
            setPadding(0, 24, 0, 0)
        }
        layout.addView(title)
        layout.addView(body)
        setContentView(layout)
    }
}

private fun ensureNotificationChannel(context: Context) {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
        val existing = manager.getNotificationChannel(REMINDER_CHANNEL_ID)
        if (existing == null) {
            val channel = NotificationChannel(
                REMINDER_CHANNEL_ID,
                "Calorie Cup Reminders",
                NotificationManager.IMPORTANCE_DEFAULT
            ).apply {
                description = "Meal, hydration, and walking reminders"
            }
            manager.createNotificationChannel(channel)
        }
    }
}
