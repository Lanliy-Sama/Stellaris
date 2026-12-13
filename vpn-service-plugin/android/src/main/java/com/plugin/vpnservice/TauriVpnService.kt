package com.plugin.vpnservice

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import android.os.ParcelFileDescriptor
import androidx.core.app.NotificationCompat
import app.tauri.plugin.JSObject

/**
 * 真正建立 TUN 设备的 VpnService。
 * 结构取自 EasyTier 官方 tauri-plugin-vpnservice：前台服务 + 常驻通知 + IPv4/IPv6 地址。
 */
class TauriVpnService : VpnService() {
    companion object {
        @JvmField
        var triggerCallback: (String, JSObject) -> Unit = { _, _ -> }

        @JvmField
        var onEstablished: ((Int) -> Unit)? = null

        @JvmField
        var self: TauriVpnService? = null

        @JvmField
        var ipv4Addr: String? = null

        @JvmField
        var routes: Array<String> = emptyArray()

        @JvmField
        var dns: String? = null

        const val IPV4_ADDR = "IPV4_ADDR"
        const val ROUTES = "ROUTES"
        const val DNS = "DNS"
        const val DISALLOWED_APPLICATIONS = "DISALLOWED_APPLICATIONS"
        const val MTU = "MTU"

        private const val NOTIFICATION_CHANNEL_ID = "astral_vpn_channel"
        private const val NOTIFICATION_ID = 1101
    }

    private var vpnInterface: ParcelFileDescriptor? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // 进程被系统回收后若以 START_STICKY 重启，intent 为 null：既没有网络配置也没有
        // 后端在读这个 TUN，留着只是一个孤儿设备 —— 直接停掉，由前端在重连时重新发起。
        if (intent == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        // 上一次 startVpn 里的 onRevoke() 会把 self 置空；若服务实例被复用（onCreate 不再执行），
        // 这里不重新登记，之后的状态查询 / 停止 / 事件都会因 self == null 而失效。
        self = this
        try {
            startVpnForegroundService()

            val args = intent.extras
            ipv4Addr = args?.getString(IPV4_ADDR)
            routes = args?.getStringArray(ROUTES) ?: emptyArray()
            dns = args?.getString(DNS)

            val pfd = createVpnInterface(args)
            vpnInterface = pfd

            val eventData = JSObject()
            eventData.put("fd", pfd.fd)
            triggerCallback("vpn_service_start", eventData)

            onEstablished?.invoke(pfd.fd)
        } catch (e: Exception) {
            println("astral vpn start failed: ${e.message}")
            // 经 startForegroundService 启动后必须尽快调用 startForeground，否则系统会
            // 以 "did not then call Service.startForeground()" 终止应用；失败路径直接停服务。
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
            onEstablished?.invoke(-1)
        }
        // 不做粘性重启：没有前端重新下发配置，重启出来的服务没有意义
        return START_NOT_STICKY
    }

    override fun onCreate() {
        super.onCreate()
        self = this
    }

    override fun onDestroy() {
        disconnect()
        stopForeground(STOP_FOREGROUND_REMOVE)
        self = null
        super.onDestroy()
    }

    override fun onRevoke() {
        disconnect()
        stopForeground(STOP_FOREGROUND_REMOVE)
        self = null
        super.onRevoke()
    }

    private fun disconnect() {
        if (self == this) {
            triggerCallback("vpn_service_stop", JSObject())
        }
        try {
            vpnInterface?.close()
        } catch (_: Exception) {
            // 忽略重复关闭
        }
        vpnInterface = null
        ipv4Addr = null
        routes = emptyArray()
        dns = null
    }

    private fun startVpnForegroundService() {
        createNotificationChannel()

        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)?.apply {
            addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        }
        val contentIntent = launchIntent?.let {
            PendingIntent.getActivity(
                this,
                0,
                it,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        }

        val notification = NotificationCompat.Builder(this, NOTIFICATION_CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_menu_manage)
            .setContentTitle("Astral VPN 正在运行")
            .setContentText("虚拟网络已连接")
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .apply { contentIntent?.let(::setContentIntent) }
            .build()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                NOTIFICATION_CHANNEL_ID,
                "Astral VPN",
                NotificationManager.IMPORTANCE_LOW
            )
            getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        }
    }

    private fun createVpnInterface(args: Bundle?): ParcelFileDescriptor {
        val builder = Builder()
            .setSession("Astral")
            .setBlocking(false)

        // extras 里存了 null 时 getInt 会得到 0：setMtu(0) 会抛异常，按未设置处理
        val requestedMtu = args?.getInt(MTU, 0) ?: 0
        val mtu = if (requestedMtu in 576..65535) requestedMtu else 1500
        val ipv4Addr = args?.getString(IPV4_ADDR) ?: "10.126.126.1/24"
        val dns = args?.getString(DNS)
        val routes = args?.getStringArray(ROUTES) ?: emptyArray()
        val disallowedApplications =
            args?.getStringArray(DISALLOWED_APPLICATIONS) ?: emptyArray()

        val ipParts = ipv4Addr.split("/")
        if (ipParts.size != 2) throw IllegalArgumentException("Invalid IP addr string")
        builder.addAddress(ipParts[0], ipParts[1].toInt())
        builder.addAddress("fd00::1", 128)

        builder.setMtu(mtu)
        dns?.let { builder.addDnsServer(it) }

        for (route in routes) {
            val parts = route.split("/")
            if (parts.size != 2) throw IllegalArgumentException("Invalid route cidr string")
            builder.addRoute(parts[0], parts[1].toInt())
        }

        for (app in disallowedApplications) {
            try {
                builder.addDisallowedApplication(app)
            } catch (_: Exception) {
                // 包名不存在时忽略
            }
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false)
        }

        return builder.establish() ?: throw IllegalStateException("Failed to init VpnService")
    }
}
