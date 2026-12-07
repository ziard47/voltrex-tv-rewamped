package com.voltrexdigital.voltrextv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.tv.material3.*
import coil.compose.AsyncImage
import com.voltrexdigital.voltrextv.core.*
import com.voltrexdigital.voltrextv.ui.PlayerScreen
import com.voltrexdigital.voltrextv.ui.VoltrexColors
import kotlinx.coroutines.Dispatchers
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
private fun VoltrexTvRoot() {
    val scope = rememberCoroutineScope()
    var countries by remember { mutableStateOf(VoltrexCoreBridge.getCachedCountries()) }
    var selectedCountry by remember { mutableStateOf(countries.firstOrNull()?.code ?: "LK") }
    var channels by remember { mutableStateOf(VoltrexCoreBridge.getCachedChannels(selectedCountry)) }
    var favIds by remember { mutableStateOf(VoltrexCoreBridge.getFavouriteIds()) }
    var availMap by remember { mutableStateOf(VoltrexCoreBridge.getAvailabilityMap()) }
    var activeTab by remember { mutableStateOf(SidebarTab.ALL) }
    var playingChannel by remember { mutableStateOf<ChannelDto?>(null) }
    var statusText by remember { mutableStateOf("Ready · TV Garden") }

    fun loadCountry(code: String) {
        selectedCountry = code
        channels = VoltrexCoreBridge.getCachedChannels(code)
        scope.launch {
            statusText = "Syncing $code..."
            val synced = withContext(Dispatchers.IO) { VoltrexCoreBridge.syncChannels(code) }
            channels = synced
            availMap = withContext(Dispatchers.IO) { VoltrexCoreBridge.getAvailabilityMap() }
            statusText = "Loaded ${synced.size} channels ($code)"
        }
    }

    LaunchedEffect(Unit) {
        withContext(Dispatchers.IO) {
            val syncedCountries = VoltrexCoreBridge.syncCountries()
            if (syncedCountries.isNotEmpty()) {
                countries = syncedCountries
                if (countries.none { it.code == selectedCountry }) {
                    selectedCountry = countries.first().code
                }
            }
            channels = VoltrexCoreBridge.syncChannels(selectedCountry)
            availMap = VoltrexCoreBridge.getAvailabilityMap()
            statusText = "Connected · ${countries.size} countries"
        }
    }

    val displayedChannels = remember(activeTab, channels, favIds) {
        when (activeTab) {
            SidebarTab.ALL -> channels
            SidebarTab.FAVOURITES -> VoltrexCoreBridge.getFavouriteChannels()
            SidebarTab.RECENT -> VoltrexCoreBridge.getRecentChannels()
        }
    }

    val activePlay = playingChannel
    if (activePlay != null) {
        PlayerScreen(
            channel = activePlay,
            isFavourite = favIds.contains(activePlay.id),
            onToggleFavourite = {
                val nowFav = VoltrexCoreBridge.toggleFavourite(activePlay.id)
                favIds = VoltrexCoreBridge.getFavouriteIds()
                if (!nowFav && activeTab == SidebarTab.FAVOURITES) {
                    // keep playing
                }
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

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(VoltrexColors.MainBg)
            .padding(16.dp),
    ) {
        // Header
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                .padding(horizontal = 18.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = "VOLTREX TV",
                    color = VoltrexColors.TextPrimary,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.Bold,
                )
                Spacer(Modifier.width(10.dp))
                Text(
                    text = "Android TV · ViU Hub",
                    color = VoltrexColors.PrimaryAccent,
                    fontSize = 13.sp,
                )
            }
            Text(text = statusText, color = VoltrexColors.TextSecondary, fontSize = 13.sp)
        }

        Spacer(Modifier.height(12.dp))

        // Two-panel 10-foot layout
        Row(modifier = Modifier.fillMaxSize(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            // Left panel (34%): Channels
            Column(
                modifier = Modifier
                    .weight(0.34f)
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
                        Button(
                            onClick = { activeTab = tab },
                            colors = ButtonDefaults.colors(
                                containerColor = if (activeTab == tab) VoltrexColors.SelectedBg else VoltrexColors.CardBg,
                            ),
                        ) {
                            Text(label, fontSize = 12.sp)
                        }
                    }
                }

                Spacer(Modifier.height(10.dp))

                LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(displayedChannels, key = { it.id }) { ch ->
                        val avail = availMap[ch.id]
                        Surface(
                            onClick = {
                                VoltrexCoreBridge.recordHistory(ch)
                                playingChannel = ch
                            },
                            onLongClick = {
                                VoltrexCoreBridge.toggleFavourite(ch.id)
                                favIds = VoltrexCoreBridge.getFavouriteIds()
                            },
                            shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(10.dp)),
                            colors = ClickableSurfaceDefaults.colors(
                                containerColor = VoltrexColors.CardBg,
                                focusedContainerColor = VoltrexColors.SelectedBg,
                            ),
                            border = ClickableSurfaceDefaults.border(
                                focusedBorder = Border(
                                    androidx.compose.foundation.BorderStroke(2.dp, VoltrexColors.PrimaryAccent)
                                ),
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = ch.name,
                                        color = VoltrexColors.TextPrimary,
                                        fontSize = 15.sp,
                                        fontWeight = FontWeight.SemiBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = ch.categoryOrLang,
                                        color = VoltrexColors.TextSecondary,
                                        fontSize = 12.sp,
                                    )
                                }
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    if (avail == AvailabilityState.LIVE || avail == AvailabilityState.DOWN) {
                                        val col = if (avail == AvailabilityState.LIVE) VoltrexColors.PrimaryAccent else VoltrexColors.Error
                                        val lbl = if (avail == AvailabilityState.LIVE) "LIVE" else "DOWN"
                                        Text(text = "● $lbl", color = col, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                    }
                                    if (favIds.contains(ch.id)) {
                                        Text(text = "★", color = VoltrexColors.Favourite, fontSize = 15.sp)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Right panel (66%): Countries
            Column(
                modifier = Modifier
                    .weight(0.66f)
                    .fillMaxHeight()
                    .background(VoltrexColors.SidebarBg, RoundedCornerShape(12.dp))
                    .border(1.dp, VoltrexColors.Border, RoundedCornerShape(12.dp))
                    .padding(12.dp),
            ) {
                Text(
                    text = "Countries (${countries.size}) · Long-press channel to toggle Favourite",
                    color = VoltrexColors.TextSecondary,
                    fontSize = 13.sp,
                )
                Spacer(Modifier.height(10.dp))

                LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 180.dp),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(countries, key = { it.code }) { country ->
                        val isSelected = country.code == selectedCountry
                        Surface(
                            onClick = { loadCountry(country.code) },
                            shape = ClickableSurfaceDefaults.shape(RoundedCornerShape(10.dp)),
                            colors = ClickableSurfaceDefaults.colors(
                                containerColor = if (isSelected) VoltrexColors.SelectedBg else VoltrexColors.CardBg,
                                focusedContainerColor = VoltrexColors.HoverBg,
                            ),
                            border = ClickableSurfaceDefaults.border(
                                focusedBorder = Border(
                                    androidx.compose.foundation.BorderStroke(2.dp, VoltrexColors.PrimaryAccent)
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
}
