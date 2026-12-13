package com.plugin.vpnservice

import android.app.Activity
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@InvokeArg
class StartVpnArgs {
    var ipv4Addr: String? = null
    var routes: Array<String> = emptyArray()
    var dns: String? = null
    var disallowedApplications: Array<String> = emptyArray()
    var mtu: Int? = null
}

@TauriPlugin
class VpnServicePlugin(private val activity: Activity) : Plugin(activity) {

    override fun load(webView: WebView) {
        // 服务侧事件（vpn_service_start / vpn_service_stop）仍转发给前端，
        // 便于界面显示真实 VPN 状态；TUN fd 由 startVpn 直接返回。
        TauriVpnService.triggerCallback = { event, data -> trigger(event, data) }
    }

    /** 检查/申请系统 VPN 授权。 */
    @Command
    fun prepareVpn(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                val intent = VpnService.prepare(activity)
                if (intent != null) {
                    startActivityForResult(invoke, intent, "onPrepareVpnResult")
                    return@runOnUiThread
                }
                val ret = JSObject()
                ret.put("granted", true)
                invoke.resolve(ret)
            } catch (e: Exception) {
                invoke.reject("申请 VPN 权限失败: ${e.message}")
            }
        }
    }

    @ActivityCallback
    fun onPrepareVpnResult(invoke: Invoke, result: ActivityResult) {
        val ret = JSObject()
        ret.put("granted", result.resultCode == Activity.RESULT_OK)
        invoke.resolve(ret)
    }

    /**
     * 启动 VpnService，等待 TUN 建立并把 fd 返回。
     * 建立动作在服务线程执行，这里用有界等待，避免 UI 线程阻塞。
     * 整个 UI 线程块都在 try/catch 里：Android 12+ 在后台调用 startForegroundService
     * 会抛 ForegroundServiceStartNotAllowedException，不接住就是整个应用崩溃。
     */
    @Command
    fun startVpn(invoke: Invoke) {
        val args = try {
            invoke.parseArgs(StartVpnArgs::class.java)
        } catch (e: Exception) {
            invoke.reject("VPN 参数无效: ${e.message}")
            return
        }
        activity.runOnUiThread {
            try {
                TauriVpnService.self?.onRevoke()

                val prepareIntent = VpnService.prepare(activity)
                val ret = JSObject()
                if (prepareIntent != null) {
                    ret.put("errorMsg", "need_prepare")
                    invoke.resolve(ret)
                    return@runOnUiThread
                }

                val intent = Intent(activity, TauriVpnService::class.java)
                intent.putExtra(TauriVpnService.IPV4_ADDR, args.ipv4Addr)
                intent.putExtra(TauriVpnService.ROUTES, args.routes)
                intent.putExtra(TauriVpnService.DNS, args.dns)
                intent.putExtra(
                    TauriVpnService.DISALLOWED_APPLICATIONS,
                    args.disallowedApplications
                )
                args.mtu?.let { intent.putExtra(TauriVpnService.MTU, it) }

                val latch = CountDownLatch(1)
                val resultFd = intArrayOf(-1)
                TauriVpnService.onEstablished = { fd ->
                    resultFd[0] = fd
                    latch.countDown()
                }

                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    activity.startForegroundService(intent)
                } else {
                    activity.startService(intent)
                }

                Thread {
                    val ok = try {
                        latch.await(8, TimeUnit.SECONDS)
                    } catch (_: InterruptedException) {
                        false
                    }
                    TauriVpnService.onEstablished = null
                    if (ok && resultFd[0] >= 0) {
                        ret.put("fd", resultFd[0])
                        invoke.resolve(ret)
                    } else if (!ok) {
                        invoke.reject("VPN 服务启动超时")
                    } else {
                        // 服务建立 TUN 失败（地址 / 路由 / 系统拒绝），不是超时
                        invoke.reject("VPN 服务建立 TUN 失败，请检查虚拟 IP 与路由配置")
                    }
                }.start()
            } catch (e: Exception) {
                TauriVpnService.onEstablished = null
                invoke.reject("VPN 服务启动失败: ${e.message}")
            }
        }
    }

    /** 关闭 VpnService 并回收 TUN。 */
    @Command
    fun stopVpn(invoke: Invoke) {
        activity.runOnUiThread {
            try {
                TauriVpnService.self?.onRevoke()
                activity.stopService(Intent(activity, TauriVpnService::class.java))
                invoke.resolve(JSObject())
            } catch (e: Exception) {
                invoke.reject("关闭 VPN 服务失败: ${e.message}")
            }
        }
    }

    @Command
    fun getVpnStatus(invoke: Invoke) {
        val ret = JSObject()
        ret.put("running", TauriVpnService.self != null)
        ret.put("ipv4Addr", TauriVpnService.ipv4Addr)
        ret.put("routes", TauriVpnService.routes)
        ret.put("dns", TauriVpnService.dns)
        invoke.resolve(ret)
    }
}
