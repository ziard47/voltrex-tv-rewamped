package com.voltrexdigital.voltrextv.ui

import android.content.Context
import android.media.AudioManager
import android.media.audiofx.LoudnessEnhancer
import android.view.KeyEvent
import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import androidx.tv.material3.Text
import com.voltrexdigital.voltrextv.core.ChannelDto
import com.voltrexdigital.voltrextv.core.VoltrexCoreBridge
import kotlinx.coroutines.delay

@OptIn(UnstableApi::class)
@Composable
fun PlayerScreen(
    channel: ChannelDto,
    isFavourite: Boolean,
    onToggleFavourite: () -> Unit,
    onPrevChannel: () -> Unit,
    onNextChannel: () -> Unit,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val directSources = remember(channel.id) { channel.sources.filter { it.isNativeDirect } }
    var sourceIndex by remember(channel.id) { mutableIntStateOf(0) }
    var statusText by remember(channel.id) { mutableStateOf("CONNECTING") }
    var errorMsg by remember(channel.id) { mutableStateOf<String?>(null) }
    var showOverlay by remember(channel.id) { mutableStateOf(true) }
    var overlayBump by remember { mutableIntStateOf(0) }
    var isPaused by remember { mutableStateOf(false) }
    var volumePercent by remember { mutableIntStateOf(120) }
    var isMuted by remember { mutableStateOf(false) }

    val playerFocusRequester = remember { FocusRequester() }
    val overlayPauseFocusRequester = remember { FocusRequester() }

    BackHandler(onBack = onBack)

    val audioManager = remember(context) {
        context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
    }

    val exoPlayer = remember(context) {
        val renderersFactory = DefaultRenderersFactory(context)
            .setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON)
        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(4_000, 18_000, 1_500, 2_500)
            .build()
        val audioAttrs = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
            .build()

        ExoPlayer.Builder(context, renderersFactory)
            .setLoadControl(loadControl)
            .build()
            .apply {
                setAudioAttributes(audioAttrs, true)
                volume = 1.0f
                playWhenReady = true
            }
    }

    var loudnessEnhancer by remember { mutableStateOf<LoudnessEnhancer?>(null) }

    fun applyAudioLevel(percent: Int, muted: Boolean) {
        if (muted || percent <= 0) {
            exoPlayer.volume = 0f
            runCatching { loudnessEnhancer?.enabled = false }
            return
        }
        exoPlayer.volume = (percent / 100f).coerceIn(0f, 1f)
        val extraBoostMb = ((percent - 100).coerceAtLeast(0)) * 18 // up to +1800 mB (+18 dB) at 200%
        runCatching {
            loudnessEnhancer?.apply {
                setTargetGain(extraBoostMb)
                enabled = extraBoostMb > 0
            }
        }
    }

    DisposableEffect(exoPlayer) {
        // Ensure system media stream isn't stuck near zero on emulators / boxes
        audioManager?.let { am ->
            val maxVol = am.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
            val curVol = am.getStreamVolume(AudioManager.STREAM_MUSIC)
            if (maxVol > 0 && curVol < (maxVol / 3)) {
                runCatching {
                    am.setStreamVolume(AudioManager.STREAM_MUSIC, (maxVol * 0.75f).toInt(), 0)
                }
            }
        }

        val listener = object : Player.Listener {
            override fun onAudioSessionIdChanged(audioSessionId: Int) {
                if (audioSessionId != C.AUDIO_SESSION_ID_UNSET && audioSessionId > 0) {
                    runCatching { loudnessEnhancer?.release() }
                    loudnessEnhancer = runCatching {
                        LoudnessEnhancer(audioSessionId)
                    }.getOrNull()
                    applyAudioLevel(volumePercent, isMuted)
                }
            }

            override fun onPlaybackStateChanged(state: Int) {
                statusText = when (state) {
                    Player.STATE_READY -> {
                        errorMsg = null
                        VoltrexCoreBridge.setAvailability(channel.id, true)
                        "LIVE"
                    }
                    Player.STATE_BUFFERING -> "CONNECTING"
                    Player.STATE_ENDED -> "DOWN"
                    else -> statusText
                }
            }

            override fun onPlayerError(error: PlaybackException) {
                if (sourceIndex + 1 < directSources.size) {
                    sourceIndex += 1
                    statusText = "CONNECTING"
                } else {
                    statusText = "DOWN"
                    val msg = error.localizedMessage ?: "Stream unavailable"
                    errorMsg = msg
                    VoltrexCoreBridge.setAvailability(channel.id, false, msg)
                }
            }
        }
        exoPlayer.addListener(listener)
        onDispose {
            exoPlayer.removeListener(listener)
            runCatching { loudnessEnhancer?.release() }
            loudnessEnhancer = null
            exoPlayer.release()
        }
    }

    LaunchedEffect(channel.id, sourceIndex) {
        val src = directSources.getOrNull(sourceIndex)
        if (src == null) {
            statusText = "DOWN"
            errorMsg = "No direct IPTV stream available for ${channel.name}."
            return@LaunchedEffect
        }
        errorMsg = null
        statusText = "CONNECTING"
        exoPlayer.setMediaItem(MediaItem.fromUri(src.url))
        exoPlayer.prepare()
        exoPlayer.playWhenReady = true
    }

    // Reclaim focus on the video surface whenever the overlay hides so OK/D-Pad wakes it back up
    LaunchedEffect(showOverlay) {
        if (!showOverlay) {
            playerFocusRequester.requestFocus()
        }
    }

    LaunchedEffect(showOverlay, overlayBump, errorMsg) {
        if (showOverlay && errorMsg == null) {
            delay(4500)
            showOverlay = false
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .focusRequester(playerFocusRequester)
            .focusable()
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) {
                showOverlay = true
                overlayBump++
            }
            .onPreviewKeyEvent { ev ->
                if (ev.nativeKeyEvent.action != KeyEvent.ACTION_DOWN) {
                    return@onPreviewKeyEvent false
                }
                val code = ev.nativeKeyEvent.keyCode

                if (!showOverlay) {
                    when (code) {
                        KeyEvent.KEYCODE_DPAD_CENTER,
                        KeyEvent.KEYCODE_ENTER,
                        KeyEvent.KEYCODE_NUMPAD_ENTER,
                        KeyEvent.KEYCODE_DPAD_UP,
                        KeyEvent.KEYCODE_DPAD_DOWN,
                        KeyEvent.KEYCODE_DPAD_LEFT,
                        KeyEvent.KEYCODE_DPAD_RIGHT,
                        KeyEvent.KEYCODE_MENU -> {
                            showOverlay = true
                            overlayBump++
                            return@onPreviewKeyEvent true
                        }
                    }
                } else {
                    overlayBump++
                }

                when (code) {
                    KeyEvent.KEYCODE_BACK -> {
                        onBack()
                        true
                    }
                    KeyEvent.KEYCODE_CHANNEL_UP, KeyEvent.KEYCODE_PAGE_UP -> {
                        onPrevChannel()
                        true
                    }
                    KeyEvent.KEYCODE_CHANNEL_DOWN, KeyEvent.KEYCODE_PAGE_DOWN -> {
                        onNextChannel()
                        true
                    }
                    KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> {
                        isPaused = !isPaused
                        exoPlayer.playWhenReady = !isPaused
                        true
                    }
                    KeyEvent.KEYCODE_VOLUME_MUTE, KeyEvent.KEYCODE_MUTE -> {
                        isMuted = !isMuted
                        applyAudioLevel(volumePercent, isMuted)
                        true
                    }
                    else -> false
                }
            }
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                PlayerView(ctx).apply {
                    useController = false
                    isFocusable = false
                    player = exoPlayer
                    layoutParams = ViewGroup.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                    )
                }
            },
        )

        if (showOverlay || errorMsg != null) {
            LaunchedEffect(showOverlay) {
                if (showOverlay) {
                    overlayPauseFocusRequester.requestFocus()
                }
            }

            // Top bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(24.dp)
                    .background(VoltrexColors.SidebarBg.copy(alpha = 0.88f), RoundedCornerShape(12.dp))
                    .padding(horizontal = 16.dp, vertical = 12.dp)
                    .align(Alignment.TopCenter),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    VoltrexIconButton(
                        kind = VoltrexIconKind.BACK,
                        onClick = onBack,
                    )
                    Spacer(Modifier.width(14.dp))
                    Column {
                        Text(
                            text = channel.name,
                            color = VoltrexColors.TextPrimary,
                            fontSize = 20.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            text = "${channel.countryCode} · ${channel.categoryOrLang}",
                            color = VoltrexColors.TextSecondary,
                            fontSize = 13.sp,
                        )
                    }
                }

                val badgeColor = when (statusText) {
                    "LIVE" -> VoltrexColors.PrimaryAccent
                    "DOWN" -> VoltrexColors.Error
                    else -> VoltrexColors.Favourite
                }
                Box(
                    modifier = Modifier
                        .background(VoltrexColors.CardBg, RoundedCornerShape(10.dp))
                        .padding(horizontal = 12.dp, vertical = 6.dp),
                ) {
                    Text(
                        text = "● $statusText",
                        color = badgeColor,
                        fontWeight = FontWeight.Bold,
                        fontSize = 13.sp,
                    )
                }
            }

            // Bottom remote controls bar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(24.dp)
                    .background(VoltrexColors.SidebarBg.copy(alpha = 0.88f), RoundedCornerShape(12.dp))
                    .padding(horizontal = 16.dp, vertical = 10.dp)
                    .align(Alignment.BottomCenter),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                VoltrexIconButton(
                    kind = VoltrexIconKind.PREV,
                    onClick = {
                        overlayBump++
                        onPrevChannel()
                    },
                )
                VoltrexIconButton(
                    kind = if (isPaused) VoltrexIconKind.PLAY else VoltrexIconKind.PAUSE,
                    active = !isPaused,
                    modifier = Modifier.focusRequester(overlayPauseFocusRequester),
                    onClick = {
                        overlayBump++
                        isPaused = !isPaused
                        exoPlayer.playWhenReady = !isPaused
                    },
                )
                VoltrexIconButton(
                    kind = VoltrexIconKind.NEXT,
                    onClick = {
                        overlayBump++
                        onNextChannel()
                    },
                )

                Spacer(Modifier.width(12.dp))

                VoltrexIconButton(
                    kind = if (isMuted) VoltrexIconKind.VOLUME_MUTE else VoltrexIconKind.VOLUME_ON,
                    active = isMuted,
                    tint = if (isMuted) VoltrexColors.Error else VoltrexColors.TextPrimary,
                    onClick = {
                        overlayBump++
                        isMuted = !isMuted
                        applyAudioLevel(volumePercent, isMuted)
                    },
                )
                VoltrexVolumeSlider(
                    volumePercent = volumePercent,
                    isMuted = isMuted,
                    onVolumeChange = { newPct ->
                        isMuted = false
                        volumePercent = newPct
                        applyAudioLevel(volumePercent, false)
                    },
                    onInteract = { overlayBump++ },
                )

                Spacer(Modifier.weight(1f))
                VoltrexButton(
                    text = if (isFavourite) "★ Favourited" else "☆ Favourite",
                    active = isFavourite,
                    textColor = if (isFavourite) VoltrexColors.Favourite else VoltrexColors.TextPrimary,
                    onClick = {
                        overlayBump++
                        onToggleFavourite()
                    },
                )
            }
        }

        if (errorMsg != null) {
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .background(VoltrexColors.SidebarBg.copy(alpha = 0.94f), RoundedCornerShape(14.dp))
                    .padding(24.dp),
            ) {
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "Stream Unavailable",
                        color = VoltrexColors.Error,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(text = errorMsg ?: "", color = VoltrexColors.TextPrimary, fontSize = 14.sp)
                    Spacer(Modifier.height(14.dp))
                    VoltrexButton(text = "Return to Channels", onClick = onBack, active = true)
                }
            }
        }
    }
}
