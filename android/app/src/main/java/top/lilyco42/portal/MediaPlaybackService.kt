package top.lilyco42.portal

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.IBinder

/**
 * Foreground MediaSession service keeping audio playback alive across screen lock
 * and exposing lockscreen / notification shade transport controls.
 */
class MediaPlaybackService : Service() {
  private var mediaSession: MediaSession? = null
  private var lastState: MediaState = MediaState()

  override fun onCreate() {
    super.onCreate()
    ensureChannel()
    mediaSession = MediaSession(this, "LilycoMediaSession").apply {
      setCallback(object : MediaSession.Callback() {
        override fun onPlay() = dispatchControl("play")
        override fun onPause() = dispatchControl("pause")
        override fun onSkipToNext() = dispatchControl("next")
        override fun onSkipToPrevious() = dispatchControl("prev")
      })
      isActive = true
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      ACTION_CONTROL -> {
        val ctrl = intent.getStringExtra(EXTRA_CONTROL).orEmpty()
        dispatchControl(ctrl)
      }
      ACTION_UPDATE -> {
        val raw = intent.getStringExtra(EXTRA_PAYLOAD).orEmpty()
        MediaState.parse(raw)?.let { state ->
          lastState = state
          updateSession(state)
          showNotification(state)
        }
      }
      ACTION_STOP -> {
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
      }
    }
    return START_NOT_STICKY
  }

  override fun onDestroy() {
    mediaSession?.isActive = false
    mediaSession?.release()
    mediaSession = null
    super.onDestroy()
  }

  override fun onBind(intent: Intent?): IBinder? = null

  private fun updateSession(state: MediaState) {
    val session = mediaSession ?: return
    val meta = MediaMetadata.Builder()
      .putString(MediaMetadata.METADATA_KEY_TITLE, state.title.ifBlank { "Lyco Music" })
      .putString(MediaMetadata.METADATA_KEY_ARTIST, state.artist.ifBlank { "Lilyco" })
      .putString(MediaMetadata.METADATA_KEY_ALBUM, state.album)
      .putLong(MediaMetadata.METADATA_KEY_DURATION, state.durationMs)
      .build()
    session.setMetadata(meta)

    val actions = PlaybackState.ACTION_PLAY or
      PlaybackState.ACTION_PAUSE or
      PlaybackState.ACTION_PLAY_PAUSE or
      PlaybackState.ACTION_SKIP_TO_NEXT or
      PlaybackState.ACTION_SKIP_TO_PREVIOUS
    val pbState = if (state.playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED
    val playback = PlaybackState.Builder()
      .setActions(actions)
      .setState(pbState, state.positionMs, if (state.playing) 1f else 0f)
      .build()
    session.setPlaybackState(playback)
  }

  private fun showNotification(state: MediaState) {
    val openIntent = Intent(this, MainActivity::class.java).apply {
      flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val contentPi = PendingIntent.getActivity(
      this,
      0,
      openIntent,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )

    val prevPi = controlPendingIntent("prev", 1)
    val togglePi = controlPendingIntent("toggle", 2)
    val nextPi = controlPendingIntent("next", 3)

    val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Notification.Builder(this, CHANNEL_ID)
    } else {
      @Suppress("DEPRECATION")
      Notification.Builder(this)
    }

    val subtitle = state.line.ifBlank { state.artist.ifBlank { "Lilyco Music" } }
    val notification = builder
      .setSmallIcon(R.mipmap.ic_launcher)
      .setContentTitle(state.title.ifBlank { "Lyco Music" })
      .setContentText(subtitle)
      .setContentIntent(contentPi)
      .setOngoing(state.playing)
      .setOnlyAlertOnce(true)
      .addAction(
        Notification.Action.Builder(
          android.R.drawable.ic_media_previous,
          "上一首",
          prevPi,
        ).build(),
      )
      .addAction(
        Notification.Action.Builder(
          if (state.playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
          if (state.playing) "暂停" else "播放",
          togglePi,
        ).build(),
      )
      .addAction(
        Notification.Action.Builder(
          android.R.drawable.ic_media_next,
          "下一首",
          nextPi,
        ).build(),
      )
      .setStyle(
        Notification.MediaStyle()
          .setMediaSession(mediaSession?.sessionToken)
          .setShowActionsInCompactView(0, 1, 2),
      )
      .build()

    runCatching {
      if (state.playing) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
          startForeground(
            NOTIFICATION_ID,
            notification,
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
          )
        } else {
          startForeground(NOTIFICATION_ID, notification)
        }
      } else {
        stopForeground(STOP_FOREGROUND_DETACH)
        val nm = getSystemService(NotificationManager::class.java)
        nm?.notify(NOTIFICATION_ID, notification)
      }
    }
  }

  private fun controlPendingIntent(action: String, code: Int): PendingIntent {
    val i = Intent(this, MediaPlaybackService::class.java).apply {
      this.action = ACTION_CONTROL
      putExtra(EXTRA_CONTROL, action)
    }
    return PendingIntent.getService(
      this,
      code,
      i,
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
    )
  }

  private fun ensureChannel() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      val nm = getSystemService(NotificationManager::class.java) ?: return
      val ch = NotificationChannel(
        CHANNEL_ID,
        "音乐播放控制",
        NotificationManager.IMPORTANCE_LOW,
      ).apply {
        description = "锁屏与通知栏播放控制及后台保活"
        setShowBadge(false)
      }
      nm.createNotificationChannel(ch)
    }
  }

  companion object {
    private const val CHANNEL_ID = "lilyco_media_playback"
    private const val NOTIFICATION_ID = 4201
    private const val ACTION_UPDATE = "top.lilyco42.portal.MEDIA_UPDATE"
    private const val ACTION_CONTROL = "top.lilyco42.portal.MEDIA_CONTROL"
    private const val ACTION_STOP = "top.lilyco42.portal.MEDIA_STOP"
    private const val EXTRA_PAYLOAD = "payload"
    private const val EXTRA_CONTROL = "control"

    @Volatile
    var onControlListener: ((String) -> Unit)? = null

    private fun dispatchControl(action: String) {
      onControlListener?.invoke(action)
    }

    fun pushUpdate(context: Context, payloadJson: String, playing: Boolean) {
      val intent = Intent(context, MediaPlaybackService::class.java).apply {
        action = ACTION_UPDATE
        putExtra(EXTRA_PAYLOAD, payloadJson)
      }
      runCatching {
        if (playing && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
          context.startForegroundService(intent)
        } else {
          context.startService(intent)
        }
      }
    }

    fun stop(context: Context) {
      val intent = Intent(context, MediaPlaybackService::class.java).apply {
        action = ACTION_STOP
      }
      runCatching { context.startService(intent) }
    }
  }
}
