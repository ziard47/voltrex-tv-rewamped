package com.voltrexdigital.voltrextv.ui

import android.view.KeyEvent
import android.view.ViewGroup
import androidx.annotation.OptIn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import androidx.tv.material3.Button
import androidx.tv.material3.ButtonDefaults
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
    var isPaused by remember { mutableStateOf(false) }

    val exoPlayer = remember(context) {
        // Tuned for 2 GB RAM Dialog ViU Hub 2.0 with hardware MediaCodec preference
        val renderersFactory = DefaultRenderersFactory(context)
            .setExtensionRendererMode(DefaultRenderersFactory.EXTENSION_RENDERER_MODE_ON)
        val loadControl = DefaultLoadControl.Builder()
            .setBufferDurationsMs(4_000, 18_000, 1_500, 2_500)
            .build()

        ExoPlayer.Builder(context, renderersFactory)
            .setLoadControl(loadControl)
            .build()
            .apply {
                playWhenReady = true
            }
    }

    DisposableEffect(exoPlayer) {
        val listener = object : Player.Listener {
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

    LaunchedEffect(showOverlay, errorMsg) {
        if (showOverlay && errorMsg == null) {
            delay(4500)
            showOverlay = false
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color.Black)
            .onPreviewKeyEvent { ev ->
                if (ev.nativeKeyEvent.action == KeyEvent.ACTION_DOWN) {
                    showOverlay = true
                    when (ev.nativeKeyEvent.keyCode) {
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
                        else -> false
                    }
                } else {
                    false
                }
            }
    ) {
        AndroidView(
            modifier = Modifier.fillMaxSize(),
            factory = { ctx ->
                PlayerView(ctx).apply {
                    useController = false
                    player = exoPlayer
                    layoutParams = ViewGroup.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT,
                    )
                }
            },
        )

        if (showOverlay || errorMsg != null) {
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
                    Button(
                        onClick = onBack,
                        colors = ButtonDefaults.colors(containerColor = VoltrexColors.CardBg),
                    ) {
                        Text("Back", color = VoltrexColors.TextPrimary)
                    }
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
                Button(onClick = onPrevChannel) { Text("Prev") }
                Button(onClick = {
                    isPaused = !isPaused
                    exoPlayer.playWhenReady = !isPaused
                }) {
                    Text(if (isPaused) "Play" else "Pause")
                }
                Button(onClick = onNextChannel) { Text("Next") }
                Spacer(Modifier.weight(1f))
                Button(onClick = onToggleFavourite) {
                    Text(
                        text = if (isFavourite) "★ Favourited" else "☆ Favourite",
                        color = if (isFavourite) VoltrexColors.Favourite else VoltrexColors.TextPrimary,
                    )
                }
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
                    Button(onClick = onBack) { Text("Return to Channels") }
                }
            }
        }
    }
}
