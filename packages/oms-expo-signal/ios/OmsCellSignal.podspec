Pod::Spec.new do |s|
  s.name = 'OmsCellSignal'
  s.version = '0.1.0'
  s.summary = 'Open Mountain Signal (OMS) cellular reachability and signal strength collector'
  s.description = 'Public NWPathMonitor reachability on iOS and TelephonyManager signal strength on Android (no READ_PHONE_STATE).'
  s.license = { :type => 'Apache-2.0' }
  s.author = 'Open Mountain Network Contributors'
  s.homepage = 'https://openmountain.org'
  s.platforms = { :ios => '16.4' }
  s.source = { :git => 'https://github.com/ondinc/open-mountain.git' }
  s.static_framework = true
  s.dependency 'ExpoModulesCore'
  s.swift_version = '5.9'
  s.source_files = '**/*.swift'
  s.pod_target_xcconfig = { 'DEFINES_MODULE' => 'YES' }
end
