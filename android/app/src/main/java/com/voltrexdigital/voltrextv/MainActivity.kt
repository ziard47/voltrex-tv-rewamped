package com.voltrexdigital.voltrextv

import android.app.Activity
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.Border
import androidx.tv.material3.ClickableSurfaceDefaults
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import coil.compose.AsyncImage
import com.voltrexdigital.voltrextv.core.*
import com.voltrexdigital.voltrextv.ui.PlayerScreen
import com.voltrexdigital.voltrextv.ui.VoltrexButton
import com.voltrexdigital.voltrextv.ui.VoltrexColors
import com.voltrexdigital.voltrextv.ui.VoltrexSearchField
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class SidebarTab { ALL, FAVOURITES, RECENT }

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        VoltrexCoreBridge.init(filesDir.absolutePath)

        setContent {
            VoltrexTvRoot()
        }
    }
}

@Composable
private fun SplashScreen(statusText: String, progress: Float) {
    val animatedProgress by animateFloatAsState(
        targetValue = progress.coerceIn(0f, 1f),
        animationSpec = tween(durationMillis = 250),
        label = "splashProgress",
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(VoltrexColors.MainBg),
    ) {
        Column(
            modifier = Modifier.align(Alignment.Center),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Image(
                painter = painterResource(id = R.drawable.voltrex_logo),
                contentDescription = "Voltrex TV Logo",
                modifier = Modifier
                    .size(96.dp)
                    .clip(RoundedCornerShape(22.dp)),
            )
            Spacer(Modifier.height(18.dp))
            Text(
                text = "VOLTREX TV",
                color = VoltrexColors.TextPrimary,
                fontSize = 28.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 1.5.sp,
            )
            Spacer(Modifier.height(22.dp))
            Box(
                modifier = Modifier
                    .width(240.dp)
                    .height(5.dp)
                    .clip(RoundedCornerShape(3.dp))
                    .background(VoltrexColors.CardBg),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxHeight()
                        .fillMaxWidth(animatedProgress)
                        .clip(RoundedCornerShape(3.dp))
                        .background(VoltrexColors.PrimaryAccent),
                )
            }
            Spacer(Modifier.height(12.dp))
            Text(
                text = statusText,
                color = VoltrexColors.TextSecondary,
                fontSize = 13.sp,
            )
        }

        Text(
            text = "Developed by Mohomed Ziard | Voltrex Digital",
            color = VoltrexColors.TextSecondary,
            fontSize = 12.sp,
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .padding(bottom = 24.dp),
        )
    }
}

@Composable
private fun VoltrexTvRoot() {
    val scope = rememberCoroutineScope()
    var countries by remember { mutableStateOf(VoltrexCoreBridge.getCachedCountries()) }
    var selectedCountry by remember { mutableStateOf(countries.firstOrNull()?.code ?: "LK") }
    var channels by remember { mutableStateOf(VoltrexCoreBridge.getCachedChannels(selectedCountry)) }
    var favIds by remember { mutableStateOf(VoltrexCoreBridge.getFavouriteIds()) }
    var availMap by remember { mutableStateOf(VoltrexCoreBridge.getAvailabilityMap()) }
    var activeTab by remember { mutableStateOf(SidebarTab.ALL) }
    var channelSearch by remember { mutableStateOf("") }
    var countrySearch by remember { mutableStateOf("") }
    var playingChannel by remember { mutableStateOf<ChannelDto?>(null) }
    var showExitDialog by remember { mutableStateOf(false) }
    var statusText by remember { mutableStateOf("Syncing TV Garden...") }
    var isErrorStatus by remember { mutableStateOf(false) }

    var splashDone by remember { mutableStateOf(false) }
    var splashProgress by remember { mutableFloatStateOf(0.15f) }
    var syncFinished by remember { mutableStateOf(false) }

    fun refreshAll() {
        scope.launch {
            statusText = "Syncing TV Garden..."
            isErrorStatus = false
            val countryRes = withContext(Dispatchers.IO) { VoltrexCoreBridge.syncCountries() }
            if (countryRes.items.isNotEmpty()) {
                countries = countryRes.items
                if (countries.none { it.code == selectedCountry }) {
                    selectedCountry = countries.first().code
                }
            }
            val chRes = withContext(Dispatchers.IO) { VoltrexCoreBridge.syncChannels(selectedCountry) }
            channels = chRes.items
            availMap = withContext(Dispatchers.IO) { VoltrexCoreBridge.getAvailabilityMap() }

            if (countryRes.error != null) {
                isErrorStatus = true
                statusText = "Offline"
            } else {
                isErrorStatus = false
                statusText = "Connected · ${countries.size} countries"
            }
            syncFinished = true
        }
    }

    fun loadCountry(code: String) {
        selectedCountry = code
        channels = VoltrexCoreBridge.getCachedChannels(code)
        scope.launch {
            statusText = "Syncing $code..."
            val synced = withContext(Dispatchers.IO) { VoltrexCoreBridge.syncChannels(code) }
            channels = synced.items
            availMap = withContext(Dispatchers.IO) { VoltrexCoreBridge.getAvailabilityMap() }
            if (synced.error != null) {
                isErrorStatus = true
                statusText = "Offline ($code)"
            } else {
                isErrorStatus = false
                statusText = "${synced.items.size} channels ($code)"
            }
        }
    }

    LaunchedEffect(Unit) {
        refreshAll()
        val steps = 15
        for (i in 1..steps) {
            delay(95)
            splashProgress = (i.toFloat() / steps).coerceAtLeast(0.15f)
            if (syncFinished && i >= 12) break
        }
        if (!syncFinished) {
            delay(700)
        }
        splashProgress = 1f
        splashDone = true
    }

    if (!splashDone) {
        SplashScreen(
            statusText = if (syncFinished) "Ready" else "Syncing TV Garden channel directory...",
            progress = splashProgress,
        )
        return
    }

    val displayedChannels = remember(activeTab, channels, favIds, channelSearch) {
        val base = when (activeTab) {
            SidebarTab.ALL -> channels
            SidebarTab.FAVOURITES -> VoltrexCoreBridge.getFavouriteChannels()
            SidebarTab.RECENT -> VoltrexCoreBridge.getRecentChannels()
        }
        val q = channelSearch.trim()
        if (q.isEmpty()) {
            base
        } else {
            base.filter {
                it.name.contains(q, ignoreCase = true) ||
                    it.categoryOrLang.contains(q, ignoreCase = true)
            }
        }
    }

    val filteredCountries = remember(countries, countrySearch) {
        val q = countrySearch.trim()
        if (q.isEmpty()) {
            countries
        } else {
            countries.filter {
                it.name.contains(q, ignoreCase = true) || it.code.contains(q, ignoreCase = true)
            }
        }
    }

    val activePlay = playingChannel
    if (activePlay != null) {
        PlayerScreen(
            channel = activePlay,
            isFavourite = favIds.contains(activePlay.id),
            onToggleFavourite = {
                VoltrexCoreBridge.toggleFavourite(activePlay.id)
                favIds = VoltrexCoreBridge.getFavouriteIds()
            },
            onPrevChannel = {
                val idx = displayedChannels.indexOfFirst { it.id == activePlay.id }
                if (displayedChannels.isNotEmpty()) {
                    val prev = displayedChannels[(idx - 1 + displayedChannels.size) % displayedChannels.size]
                    VoltrexCoreBridge.recordHistory(prev)
                    playingChannel = prev
                }
            },
            onNextChannel = {
                val idx = displayedChannels.indexOfFirst { it.id == activePlay.id }
                if (displayedChannels.isNotEmpty()) {
                    val next = displayedChannels[(idx + 1) % displayedChannels.size]
                    VoltrexCoreBridge.recordHistory(next)
                    playingChannel = next
                }
            },
            onBack = {
                playingChannel = null
                availMap = VoltrexCoreBridge.getAvailabilityMap()
            },
        )
        return
    }

    val context = LocalContext.current
    BackHandler {
        showExitDialog = !showExitDialog
    }

    Box(modifier = Modifier.fillMaxSize()) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(VoltrexColors.MainBg)
            .padding(14.dp),
    ) {
        // Redesigned Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Image(
                    painter = painterResource(id = R.drawable.voltrex_logo),
                    contentDescription = "Voltrex TV",
                    modifier = Modifier
                        .size(30.dp)
                        .clip(RoundedCornerShape(7.dp)),
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "VOLTREX TV",
                    color = VoltrexColors.TextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                    letterSpacing = 0.8.sp,
                )
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier
                        .background(VoltrexColors.CardBg, RoundedCornerShape(20.dp))
                        .border(1.dp, VoltrexColors.Border, RoundedCornerShape(20.dp))
                        .padding(horizontal = 10.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(
                                if (isErrorStatus) VoltrexColors.Error else VoltrexColors.PrimaryAccent
                            ),
                    )
                    Text(
                        text = statusText,
                        color = VoltrexColors.TextSecondary,
                        fontSize = 12.sp,
                    )
                }

                VoltrexButton(
                    text = "Refresh",
                    onClick = { refreshAll() },
                    fontSizeSp = 12,
                )
            }
        }

        Spacer(Modifier.height(10.dp))

        // Two-panel 10-foot layout
        Row(modifier = Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            // Left panel (35%): Channels
            Column(
                modifier = Modifier
                    .weight(0.35f)
                    .fillMaxHeight()
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(
                        SidebarTab.ALL to "All",
                        SidebarTab.FAVOURITES to "Fav (${favIds.size})",
                        SidebarTab.RECENT to "Recent",
                    ).forEach { (tab, label) ->
                        VoltrexButton(
                            text = label,
                            active = activeTab == tab,
                            onClick = { activeTab = tab },
                            fontSizeSp = 12,
                        )
                    }
                }

                Spacer(Modifier.height(8.dp))

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    VoltrexSearchField(
                        value = channelSearch,
                        onValueChange = { channelSearch = it },
                        placeholder = "Search channels...",
                        modifier = Modifier.weight(1f),
                    )
                    if (channelSearch.isNotEmpty()) {
                        VoltrexButton(
                            text = "Clear",
                            onClick = { channelSearch = "" },
                            fontSizeSp = 11,
                        )
                    }
                }

                Spacer(Modifier.height(8.dp))

                val selectedCountryObj = countries.firstOrNull { it.code == selectedCountry }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(
                        text = when (activeTab) {
                            SidebarTab.ALL -> selectedCountryObj?.name ?: selectedCountry
                            SidebarTab.FAVOURITES -> "Favourites"
                            SidebarTab.RECENT -> "Recently Watched"
                        },
                        color = VoltrexColors.TextPrimary,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "${displayedChannels.size} ch",
                        color = VoltrexColors.TextSecondary,
                        fontSize = 12.sp,
                    )
                }

                Spacer(Modifier.height(8.dp))

                LazyColumn(
                    contentPadding = PaddingValues(4.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp),
                ) {
                    items(displayedChannels, key = { it.id }) { ch ->
                        val avail = availMap[ch.id]
                        val initials = remember(ch.name) {
                            ch.name.split(" ")
                                .filter { it.isNotEmpty() }
                                .take(2)
                                .mapNotNull { it.firstOrNull()?.uppercaseChar() }
                                .joinToString("")
                                .ifEmpty { "TV" }
                        }

                        Surface(
                            onClick = {
                                VoltrexCoreBridge.recordHistory(ch)
                                playingChannel = ch
                            },
                            onLongClick = {
                                VoltrexCoreBridge.toggleFavourite(ch.id)
                                favIds = VoltrexCoreBridge.getFavouriteIds()
                            },
                            scale = ClickableSurfaceDefaults.scale(focusedScale = 1.0f),
                            shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(9.dp)),
                            colors = ClickableSurfaceDefaults.colors(
                                containerColor = VoltrexColors.CardBg,
                                focusedContainerColor = VoltrexColors.SelectedBg,
                            ),
                            border = ClickableSurfaceDefaults.border(
                                focusedBorder = Border(
                                    BorderStroke(2.dp, VoltrexColors.PrimaryAccent)
                                ),
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(32.dp)
                                        .clip(RoundedCornerShape(7.dp))
                                        .background(VoltrexColors.MainBg),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Text(
                                        text = initials,
                                        color = VoltrexColors.PrimaryAccent,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                                Spacer(Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = ch.name,
                                        color = VoltrexColors.TextPrimary,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = ch.categoryOrLang,
                                        color = VoltrexColors.TextSecondary,
                                        fontSize = 11.sp,
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    if (avail == AvailabilityState.LIVE || avail == AvailabilityState.DOWN) {
                                        val col = if (avail == AvailabilityState.LIVE) {
                                            VoltrexColors.PrimaryAccent
                                        } else {
                                            VoltrexColors.Error
                                        }
                                        val lbl = if (avail == AvailabilityState.LIVE) "LIVE" else "DOWN"
                                        Box(
                                            modifier = Modifier
                                                .background(VoltrexColors.MainBg, RoundedCornerShape(10.dp))
                                                .border(1.dp, col, RoundedCornerShape(10.dp))
                                                .padding(horizontal = 6.dp, vertical = 2.dp),
                                        ) {
                                            Text(
                                                text = "● $lbl",
                                                color = col,
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                    }
                                    if (favIds.contains(ch.id)) {
                                        Text(
                                            text = "★",
                                            color = VoltrexColors.Favourite,
                                            fontSize = 15.sp,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Right panel (65%): Countries
            Column(
                modifier = Modifier
                    .weight(0.65f)
                    .fillMaxHeight()
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    VoltrexSearchField(
                        value = countrySearch,
                        onValueChange = { countrySearch = it },
                        placeholder = "Search countries...",
                        modifier = Modifier.weight(1f),
                    )
                    if (countrySearch.isNotEmpty()) {
                        VoltrexButton(
                            text = "Clear",
                            onClick = { countrySearch = "" },
                            fontSizeSp = 12,
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))

                LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 180.dp),
                    contentPadding = PaddingValues(4.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(filteredCountries, key = { it.code }) { country ->
                        val isSelected = country.code == selectedCountry
                        Surface(
                            onClick = { loadCountry(country.code) },
                            scale = ClickableSurfaceDefaults.scale(focusedScale = 1.0f),
                            shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(10.dp)),
                            colors = ClickableSurfaceDefaults.colors(
                                containerColor = if (isSelected) VoltrexColors.SelectedBg else VoltrexColors.CardBg,
                                focusedContainerColor = VoltrexColors.HoverBg,
                            ),
                            border = ClickableSurfaceDefaults.border(
                                border = if (isSelected) {
                                    Border(BorderStroke(1.dp, VoltrexColors.PrimaryAccent))
                                } else {
                                    Border.None
                                },
                                focusedBorder = Border(
                                    BorderStroke(2.dp, VoltrexColors.PrimaryAccent)
                                ),
                            ),
                        ) {
                            Row(
                                modifier = Modifier.padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                AsyncImage(
                                    model = country.flagUrl,
                                    contentDescription = country.name,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier
                                        .size(34.dp, 24.dp)
                                        .clip(RoundedCornerShape(4.dp)),
                                )
                                Spacer(Modifier.width(10.dp))
                                Column {
                                    Text(
                                        text = country.name,
                                        color = VoltrexColors.TextPrimary,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${country.channelCount} channels",
                                        color = VoltrexColors.TextSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showExitDialog) {
        val cancelFocus = remember { FocusRequester() }
        LaunchedEffect(Unit) {
            cancelFocus.requestFocus()
        }

        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black.copy(alpha = 0.72f)),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .width(360.dp)
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(14.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(14.dp))
                    .padding(24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Text(
                    text = "Do you want to exit?",
                    color = VoltrexColors.TextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "Voltrex TV will close.",
                    color = VoltrexColors.TextSecondary,
                    fontSize = 13.sp,
                )
                Spacer(Modifier.height(20.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    VoltrexButton(
                        text = "Cancel",
                        active = true,
                        modifier = Modifier.focusRequester(cancelFocus),
                        onClick = { showExitDialog = false },
                    )
                    VoltrexButton(
                        text = "Exit",
                        textColor = VoltrexColors.Error,
                        onClick = { (context as? Activity)?.finish() },
                    )
                }
            }
        }
    }
    }
}
