import ExpoModulesCore
import Network

public final class OmsCellSignalModule: Module {
  private let queue = DispatchQueue(label: "org.openmountain.signal.monitor")
  private let lock = NSLock()
  private var monitor: NWPathMonitor?
  private var latestPath: NWPath?

  private func ensureMonitorStarted() {
    lock.lock()
    defer { lock.unlock() }
    if monitor != nil { return }
    let m = NWPathMonitor()
    m.pathUpdateHandler = { [weak self] path in
      guard let self else { return }
      self.lock.lock()
      self.latestPath = path
      self.lock.unlock()
    }
    m.start(queue: queue)
    monitor = m
  }

  public func definition() -> ModuleDefinition {
    Name("OmsCellSignal")

    OnDestroy {
      self.lock.lock()
      let m = self.monitor
      self.monitor = nil
      self.latestPath = nil
      self.lock.unlock()
      m?.cancel()
    }

    AsyncFunction("getSnapshotAsync") { () -> [String: Any?] in
      self.ensureMonitorStarted()
      self.lock.lock()
      let path = self.latestPath
      self.lock.unlock()

      let reachable = path?.status == .satisfied
      let isCellular = path?.usesInterfaceType(.cellular) ?? false
      let isWifi = path?.usesInterfaceType(.wifi) ?? false
      let radio = (!reachable && !isWifi) ? "none" : "unknown"

      return [
        "platform": "ios",
        "reachable": reachable,
        "isCellular": isCellular,
        "isWifi": isWifi,
        "carrier": nil,
        "radio": radio,
        "dbm": nil,
        "level": nil,
      ]
    }
  }
}
