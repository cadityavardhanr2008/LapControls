package app.lapcontrols

import android.content.Context
import android.content.Intent
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.util.Log
import java.io.ByteArrayInputStream
import java.io.Closeable
import java.io.IOException
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.ServerSocket
import java.net.Socket
import java.security.GeneralSecurityException
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.util.Optional
import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.SSLSocketFactory
import javax.net.ssl.TrustManagerFactory
import kotlin.concurrent.thread

/**
 * The way to the computer. The panel connects to a port on this device, and from there everything travels encrypted:
 * through the cable if it is in, over Wi-Fi if it is not.
 */
class Route(context: Context) : Closeable {
    private val saved = context.getSharedPreferences("computer", Context.MODE_PRIVATE)
    private val network = context.getSystemService(NsdManager::class.java)
    private val door = ServerSocket(0, 8, HERE)

    @Volatile private var cable = 0

    val port get() = door.localPort

    /** What the panel shows the computer to be let in. Null until it was connected once, by cable or by code. */
    val key: String? get() = saved.getString("key", null)

    init {
        thread(isDaemon = true) {
            while (!door.isClosed) {
                val panel = try { door.accept() } catch (_: IOException) { continue }
                thread(isDaemon = true) { carry(panel) }
            }
        }
    }

    /** The key it had for the same computer before, so that this device doesn't turn up there twice. */
    val was: String? get() = saved.getString("was", null)

    /** Whether this is the computer that it knows, with the same key. */
    fun knows(given: Intent) = key != null && key == given.getStringExtra("key") && saved.getString("cert", null) == given.getStringExtra("cert")

    /** Remembers the computer at the other end of the cable, or the one whose code was scanned. */
    fun learn(given: Intent) {
        val text = { name: String -> given.getStringExtra(name).orEmpty() }
        if (!text("key").matches(KEY) || !text("cert").matches(HEX)) return
        if (given.hasExtra("cable")) cable = given.getIntExtra("cable", 0)
        val keep = saved.edit().putInt("port", given.getIntExtra("port", 0))
        if (text("key") != key) keep.putString("was", key.takeIf { saved.getString("cert", null) == text("cert") })
        for (name in listOf("key", "cert", "name", "address")) keep.putString(name, text(name))
        keep.apply()
    }

    private fun carry(panel: Socket) {
        val computer = reach() ?: return panel.close()
        thread(isDaemon = true) { copy(computer, panel) }
        copy(panel, computer)
    }

    /** When one side ends, so does the other. */
    private fun copy(from: Socket, to: Socket) {
        try { from.getInputStream().copyTo(to.getOutputStream(), 16 * 1024) } catch (_: IOException) { }
        for (end in listOf(from, to)) try { end.close() } catch (_: IOException) { }
    }

    private fun reach(): Socket? {
        connect(HERE, cable)?.let { return it }
        val address = saved.getString("address", "").orEmpty()
        if (address.matches(NUMBERS)) connect(InetAddress.getByName(address), saved.getInt("port", 0))?.let { return it }
        // it has a new address, or this is another network
        val found = find() ?: return null
        val host = found.host ?: return null
        return connect(host, found.port)?.also { saved.edit().putString("address", host.hostAddress).putInt("port", found.port).apply() }
    }

    private fun connect(address: InetAddress, port: Int): Socket? {
        if (port !in 1..65535) return null
        val plain = Socket()
        return try {
            plain.connect(InetSocketAddress(address, port), 2000)
            plain.tcpNoDelay = true
            (onlyOurs().createSocket(plain, "lapcontrols", port, true) as SSLSocket).apply {
                soTimeout = 5000
                startHandshake() // fails unless it is the computer that it was introduced to
                soTimeout = 0
            }
        } catch (e: IOException) {
            failed(plain, port, e)
        } catch (e: GeneralSecurityException) {
            failed(plain, port, e)
        }
    }

    private fun failed(socket: Socket, port: Int, why: Exception): Socket? {
        Log.i("LapControls", "no way through port $port: $why")
        socket.close()
        return null
    }

    /** Trusts one certificate, the computer's own, and no authority in the world. */
    private fun onlyOurs(): SSLSocketFactory {
        val bytes = saved.getString("cert", "").orEmpty().chunked(2).map { it.toInt(16).toByte() }.toByteArray()
        val store = KeyStore.getInstance(KeyStore.getDefaultType()).apply {
            load(null, null)
            setCertificateEntry("computer", CertificateFactory.getInstance("X.509").generateCertificate(ByteArrayInputStream(bytes)))
        }
        val check = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(store) }
        return SSLContext.getInstance("TLS").apply { init(null, check.trustManagers, null) }.socketFactory
    }

    /** Asks the network where the computer is now. */
    @Suppress("DEPRECATION") // the replacement needs Android 14
    private fun find(): NsdServiceInfo? {
        val answer = ArrayBlockingQueue<Optional<NsdServiceInfo>>(1)
        val wanted = NsdServiceInfo().apply {
            serviceName = saved.getString("name", null) ?: return null
            serviceType = "_lapcontrols._tcp"
        }
        network.resolveService(wanted, object : NsdManager.ResolveListener {
            override fun onServiceResolved(info: NsdServiceInfo) { answer.offer(Optional.of(info)) }
            override fun onResolveFailed(info: NsdServiceInfo, error: Int) { answer.offer(Optional.empty()) }
        })
        return answer.poll(4, TimeUnit.SECONDS)?.orElse(null)
    }

    override fun close() = door.close()

    private companion object {
        /** Not getLoopbackAddress(): on Android that is ::1, where neither the panel nor the cable looks. */
        val HERE: InetAddress = InetAddress.getByAddress(byteArrayOf(127, 0, 0, 1))
        val KEY = Regex("[0-9a-f]{64}")
        val HEX = Regex("([0-9a-f]{2})+")
        val NUMBERS = Regex("[0-9.]{7,15}")
    }
}
