package com.voltrexdigital.voltrextv.core

import org.json.JSONArray
import org.json.JSONObject

data class CountryDto(
    val code: String,
    val name: String,
    val channelCount: Int,
) {
    val flagUrl: String
        get() {
            val cdn = when (val lc = code.lowercase()) {
                "uk" -> "gb"
                "el" -> "gr"
                else -> lc
            }
            return "https://flagcdn.com/w80/$cdn.png"
        }
}

data class StreamSourceDto(
    val url: String,
    val kind: String,
    val label: String,
) {
    val isNativeDirect: Boolean get() = kind != "YouTubeEmbed"
}

data class ChannelDto(
    val id: String,
    val name: String,
    val countryCode: String,
    val categoryOrLang: String,
    val languages: List<String>,
    val categories: List<String>,
    val sources: List<StreamSourceDto>,
    val isGeoBlocked: Boolean,
    val rawJson: String,
)

enum class AvailabilityState { UNKNOWN, LIVE, DOWN, GEO }

data class SyncResult<T>(val items: List<T>, val error: String?)

object VoltrexCoreBridge {
    init {
        System.loadLibrary("voltrex_android")
    }

    private external fun nativeInit(dataDir: String): String
    private external fun nativeGetCachedCountries(): String
    private external fun nativeSyncCountries(): String
    private external fun nativeGetCachedChannels(countryCode: String): String
    private external fun nativeSyncChannels(countryCode: String): String
    private external fun nativeFetchAllChannels(): String
    private external fun nativeFetchChannelsByCategory(category: String): String
    private external fun nativeGetFavouriteIds(): String
    private external fun nativeToggleFavourite(channelId: String): Boolean
    private external fun nativeGetFavouriteCountryCodes(): String
    private external fun nativeToggleCountryFavourite(countryCode: String): Boolean
    private external fun nativeGetFavouriteChannels(): String
    private external fun nativeRecordHistory(channelJson: String)
    private external fun nativeGetRecentChannels(limit: Int): String
    private external fun nativeSetAvailability(channelId: String, online: Boolean, reason: String)
    private external fun nativeGetAvailabilityMap(): String

    fun init(dataDir: String): Boolean {
        val resp = JSONObject(nativeInit(dataDir))
        return resp.optBoolean("ok", false)
    }

    fun getCachedCountries(): List<CountryDto> = parseCountries(nativeGetCachedCountries())
    fun syncCountries(): SyncResult<CountryDto> {
        val obj = JSONObject(nativeSyncCountries())
        val items = parseCountries(obj.optJSONArray("items")?.toString() ?: "[]")
        val err = if (obj.isNull("error")) null else obj.optString("error")
        return SyncResult(items, err)
    }
    fun getCachedChannels(code: String): List<ChannelDto> = parseChannels(nativeGetCachedChannels(code))
    fun syncChannels(code: String): SyncResult<ChannelDto> {
        val obj = JSONObject(nativeSyncChannels(code))
        val items = parseChannels(obj.optJSONArray("items")?.toString() ?: "[]")
        val err = if (obj.isNull("error")) null else obj.optString("error")
        return SyncResult(items, err)
    }
    fun fetchAllChannels(): SyncResult<ChannelDto> {
        val obj = JSONObject(nativeFetchAllChannels())
        val items = parseChannels(obj.optJSONArray("items")?.toString() ?: "[]")
        val err = if (obj.isNull("error")) null else obj.optString("error")
        return SyncResult(items, err)
    }

    fun fetchChannelsByCategory(category: String): SyncResult<ChannelDto> {
        val obj = JSONObject(nativeFetchChannelsByCategory(category))
        val items = parseChannels(obj.optJSONArray("items")?.toString() ?: "[]")
        val err = if (obj.isNull("error")) null else obj.optString("error")
        return SyncResult(items, err)
    }

    fun getFavouriteIds(): Set<String> {
        val arr = JSONArray(nativeGetFavouriteIds())
        val out = HashSet<String>(arr.length())
        for (i in 0 until arr.length()) out.add(arr.getString(i))
        return out
    }

    fun toggleFavourite(channelId: String): Boolean = nativeToggleFavourite(channelId)

    fun getFavouriteCountryCodes(): Set<String> {
        val arr = JSONArray(nativeGetFavouriteCountryCodes())
        val out = HashSet<String>(arr.length())
        for (i in 0 until arr.length()) out.add(arr.getString(i))
        return out
    }

    fun toggleCountryFavourite(countryCode: String): Boolean =
        nativeToggleCountryFavourite(countryCode)
    fun getFavouriteChannels(): List<ChannelDto> = parseChannels(nativeGetFavouriteChannels())
    fun recordHistory(channel: ChannelDto) = nativeRecordHistory(channel.rawJson)
    fun getRecentChannels(limit: Int = 40): List<ChannelDto> = parseChannels(nativeGetRecentChannels(limit))
    fun setAvailability(channelId: String, online: Boolean, reason: String = "") =
        nativeSetAvailability(channelId, online, reason)

    fun getAvailabilityMap(): Map<String, AvailabilityState> {
        val obj = JSONObject(nativeGetAvailabilityMap())
        val map = HashMap<String, AvailabilityState>()
        val keys = obj.keys()
        while (keys.hasNext()) {
            val k = keys.next()
            val v = obj.opt(k)
            val state = when {
                v is JSONObject && v.has("Online") -> AvailabilityState.LIVE
                v is JSONObject && v.has("Offline") -> AvailabilityState.DOWN
                v is String && v == "GeoBlocked" -> AvailabilityState.GEO
                else -> AvailabilityState.UNKNOWN
            }
            if (state != AvailabilityState.UNKNOWN) map[k] = state
        }
        return map
    }

    private fun parseCountries(json: String): List<CountryDto> {
        val arr = JSONArray(json)
        val out = ArrayList<CountryDto>(arr.length())
        for (i in 0 until arr.length()) {
            val o = arr.getJSONObject(i)
            out.add(
                CountryDto(
                    code = o.optString("code"),
                    name = o.optString("name"),
                    channelCount = o.optInt("channel_count", 0),
                )
            )
        }
        return out
    }

    private fun parseChannels(json: String): List<ChannelDto> {
        val arr = JSONArray(json)
        val out = ArrayList<ChannelDto>(arr.length())
        for (i in 0 until arr.length()) {
            val o = arr.getJSONObject(i)
            val srcsArr = o.optJSONArray("sources") ?: JSONArray()
            val sources = ArrayList<StreamSourceDto>(srcsArr.length())
            for (j in 0 until srcsArr.length()) {
                val s = srcsArr.getJSONObject(j)
                sources.add(
                    StreamSourceDto(
                        url = s.optString("url"),
                        kind = s.optString("kind"),
                        label = s.optString("label"),
                    )
                )
            }
            val cats = o.optJSONArray("categories")
            val catList = ArrayList<String>()
            if (cats != null) {
                for (k in 0 until cats.length()) {
                    val c = cats.optString(k).trim()
                    if (c.isNotEmpty()) catList.add(c)
                }
            }
            val langs = o.optJSONArray("languages")
            val langList = ArrayList<String>()
            if (langs != null) {
                for (k in 0 until langs.length()) {
                    val l = langs.optString(k).trim()
                    if (l.isNotEmpty()) langList.add(l)
                }
            }
            val sub = when {
                catList.isNotEmpty() -> catList[0]
                langList.isNotEmpty() -> langList[0]
                else -> o.optString("country_code")
            }
            out.add(
                ChannelDto(
                    id = o.optString("id"),
                    name = o.optString("name"),
                    countryCode = o.optString("country_code"),
                    categoryOrLang = sub,
                    languages = langList,
                    categories = catList,
                    sources = sources.sortedBy { if (it.isNativeDirect) 0 else 1 },
                    isGeoBlocked = o.optBoolean("is_geo_blocked", false),
                    rawJson = o.toString(),
                )
            )
        }
        return out
    }
}
