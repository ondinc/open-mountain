(function () {
  var cfg = window.__OMS_PAGE_CFG__ || {};
  var CARRIER_LABELS = cfg.carrierLabels || {};
  var initialCenter = cfg.initialCenter || [136, 30];

  function carrierLabel(code) {
    if (!code || code === 'unknown') return 'unknown';
    if (CARRIER_LABELS[code]) return CARRIER_LABELS[code];
    if (String(code).indexOf('mccmnc:') === 0) return 'MCC/MNC ' + String(code).slice(7);
    return String(code);
  }
  function escapeHtml(s) {
    return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  }

  var mapEl = document.getElementById('oms-map');
  if (!mapEl || typeof maplibregl === 'undefined') return;

  var LIGHT_STYLE = 'https://tiles.openfreemap.org/styles/liberty';
  var DARK_STYLE = 'https://tiles.openfreemap.org/styles/dark';
  var REGIONS = {
    global: { center: initialCenter, zoom: 1.65 },
    japan: { center: [137.8, 36.2], zoom: 5.1 },
    alps: { center: [8.4, 46.5], zoom: 6.2 },
    'north-america': { center: [-110.5, 43.2], zoom: 4.1 },
    himalaya: { center: [84.5, 28.2], zoom: 5.7 },
    oceania: { center: [152.0, -33.0], zoom: 3.4 }
  };

  var currentCarrier = 'all';
  var currentNetwork = 'smartphone';
  var activeProjection = 'globe';
  var lastGeoJson = { type: 'FeatureCollection', features: [] };

  function isDark() {
    return document.documentElement.dataset.theme === 'dark';
  }

  var map = new maplibregl.Map({
    container: 'oms-map',
    style: isDark() ? DARK_STYLE : LIGHT_STYLE,
    center: REGIONS.global.center,
    zoom: REGIONS.global.zoom,
    attributionControl: true
  });
  map.addControl(new maplibregl.NavigationControl(), 'top-right');
  if (typeof maplibregl.GlobeControl === 'function') {
    map.addControl(new maplibregl.GlobeControl(), 'top-right');
  }
  if (typeof maplibregl.GeolocateControl === 'function') {
    map.addControl(
      new maplibregl.GeolocateControl({
        positionOptions: { enableHighAccuracy: true },
        trackUserLocation: false
      }),
      'top-right'
    );
  }

  function applySkyAndProjection() {
    if (typeof map.setProjection === 'function') {
      try { map.setProjection({ type: activeProjection }); } catch (e) {}
    }
    if (typeof map.setSky === 'function') {
      try {
        map.setSky({
          'atmosphere-blend': ['interpolate', ['linear'], ['zoom'], 0, isDark() ? 0.65 : 0.72, 4, 0]
        });
      } catch (e) {}
    }
  }

  function ensureOmsLayers() {
    var src = map.getSource('oms-cells');
    if (src) {
      src.setData(lastGeoJson);
      return;
    }
    map.addSource('oms-cells', { type: 'geojson', data: lastGeoJson });
    map.addLayer({
      id: 'oms-halo',
      type: 'circle',
      source: 'oms-cells',
      maxzoom: 8,
      paint: {
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 0, 8, 4, 14, 8, 18],
        'circle-color': [
          'match', ['get', 'status'],
          'good', '#16a34a',
          'weak', '#d97706',
          'offline', '#dc2626',
          '#737373'
        ],
        'circle-opacity': ['interpolate', ['linear'], ['zoom'], 0, 0.28, 7, 0.12],
        'circle-blur': 0.8
      }
    });
    map.addLayer({
      id: 'oms-circles',
      type: 'circle',
      source: 'oms-cells',
      paint: {
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 3.5, 5, 5, 10, 6.5, 14, 9, 17, 13],
        'circle-color': [
          'match', ['get', 'status'],
          'good', '#16a34a',
          'weak', '#d97706',
          'offline', '#dc2626',
          '#737373'
        ],
        'circle-opacity': 0.9,
        'circle-stroke-color': isDark() ? '#0c0c0c' : '#ffffff',
        'circle-stroke-width': 1
      }
    });
  }

  async function refreshStats() {
    try {
      var res = await fetch('/api/v1/stats');
      if (!res.ok) return;
      var s = await res.json();
      var cc = document.getElementById('map-cell-count');
      var sc = document.getElementById('map-sample-count');
      var cells = s.totalCells || 0;
      var samples = s.totalSamples || 0;
      if (currentNetwork === 'smartphone' && typeof s.smartphoneCells === 'number') {
        cells = s.smartphoneCells;
        samples = s.smartphoneSamples || 0;
      } else if (currentNetwork === 'ltem' && typeof s.ltemCells === 'number') {
        cells = s.ltemCells;
        samples = s.ltemSamples || 0;
      }
      if (cc) cc.textContent = Number(cells).toLocaleString();
      if (sc) sc.textContent = Number(samples).toLocaleString();
    } catch (e) {}
  }

  function lonToTileX(lon, z) {
    var n = Math.pow(2, z);
    return Math.floor(((lon + 180) / 360) * n);
  }
  function latToTileY(lat, z) {
    var n = Math.pow(2, z);
    var clamped = Math.max(-85.0511, Math.min(85.0511, lat));
    var rad = (clamped * Math.PI) / 180;
    return Math.floor(((1 - Math.log(Math.tan(rad) + 1 / Math.cos(rad)) / Math.PI) / 2) * n);
  }

  var loadSeq = 0;
  async function loadViewportTiles() {
    var seq = ++loadSeq;
    var zoom = Math.round(map.getZoom());
    var tileZoom = zoom <= 2 ? 2 : zoom <= 5 ? 5 : zoom <= 8 ? 8 : zoom <= 11 ? 11 : 13;
    try {
      var bounds = map.getBounds();
      var n = Math.pow(2, tileZoom);
      var xMin = Math.max(0, lonToTileX(bounds.getWest(), tileZoom));
      var xMax = Math.min(n - 1, lonToTileX(bounds.getEast(), tileZoom));
      var yMin = Math.max(0, latToTileY(bounds.getNorth(), tileZoom));
      var yMax = Math.min(n - 1, latToTileY(bounds.getSouth(), tileZoom));

      var tiles = [];
      if ((xMax - xMin + 1) * (yMax - yMin + 1) <= 16 && tileZoom >= 5) {
        for (var tx = xMin; tx <= xMax; tx++) {
          for (var ty = yMin; ty <= yMax; ty++) {
            tiles.push('/api/v1/oms/tiles/' + tileZoom + '/' + tx + '/' + ty + '.geojson?carrier=' + encodeURIComponent(currentCarrier) + '&network=' + encodeURIComponent(currentNetwork));
          }
        }
      } else {
        tiles.push('/api/v1/signal.geojson?carrier=' + encodeURIComponent(currentCarrier) + '&network=' + encodeURIComponent(currentNetwork));
      }

      var responses = await Promise.all(tiles.map(function (u) {
        return fetch(u).then(function (r) { return r.ok ? r.json() : null; }).catch(function () { return null; });
      }));
      if (seq !== loadSeq) return;

      var seen = {};
      var features = [];
      responses.forEach(function (data) {
        if (!data || !Array.isArray(data.features)) return;
        data.features.forEach(function (f) {
          var id = f && f.properties && f.properties.id;
          if (id && seen[id]) return;
          if (id) seen[id] = true;
          features.push(f);
        });
      });

      lastGeoJson = { type: 'FeatureCollection', features: features };
      var src = map.getSource('oms-cells');
      if (src) {
        src.setData(lastGeoJson);
      } else if (map.isStyleLoaded()) {
        ensureOmsLayers();
      }
      refreshStats();
    } catch (e) {}
  }

  map.on('style.load', function () {
    applySkyAndProjection();
    ensureOmsLayers();
  });

  map.on('load', loadViewportTiles);
  map.on('moveend', loadViewportTiles);

  map.on('click', 'oms-circles', function (e) {
    var f = e.features && e.features[0];
    if (!f) return;
    var p = f.properties || {};
    var rate = Math.round(Number(p.reachableRate || 0) * 100);
    var breakdown = [];
    if (Array.isArray(p.carrierBreakdown)) {
      breakdown = p.carrierBreakdown;
    } else if (typeof p.carrierBreakdown === 'string') {
      try { breakdown = JSON.parse(p.carrierBreakdown); } catch (err) { breakdown = []; }
    }
    var carrierLines = breakdown.slice(0, 3).map(function (b) {
      return escapeHtml(carrierLabel(b.carrier)) + ': ' + Math.round(Number(b.reachableRate || 0) * 100) + '% (' + Number(b.sampleCount || 0) + ')';
    }).join('<br/>');
    var radioLine = '';
    if (p.dominantRadio === 'lte-m') {
      radioLine = 'Radio: <b>LTE-M (IoT)</b><br/>';
    } else if (p.dominantRadio && p.dominantRadio !== 'unknown' && p.dominantRadio !== 'none') {
      radioLine = 'Radio: ' + escapeHtml(String(p.dominantRadio).toUpperCase()) + '<br/>';
    }
    var html = '<strong>' + escapeHtml(p.id || '') + '</strong><br/>'
      + 'Status: <b>' + escapeHtml(p.status || '') + '</b> (' + rate + '%)<br/>'
      + radioLine
      + 'Samples: ' + Number(p.sampleCount || 0) + ' (' + escapeHtml(p.confidence || 'low') + ')<br/>'
      + (p.avgDbm != null ? 'Avg dBm: ' + escapeHtml(p.avgDbm) + '<br/>' : '')
      + (carrierLines ? carrierLines + '<br/>' : '')
      + 'Sources: ' + Number(p.sourceCount || 1) + ' · ' + escapeHtml(p.lastObservedDate || '');
    new maplibregl.Popup().setLngLat(e.lngLat).setHTML(html).addTo(map);
  });
  map.on('mouseenter', 'oms-circles', function () { map.getCanvas().style.cursor = 'pointer'; });
  map.on('mouseleave', 'oms-circles', function () { map.getCanvas().style.cursor = ''; });

  map.on('click', function (e) {
    var latInput = document.getElementById('spot-lat');
    var lonInput = document.getElementById('spot-lon');
    if (latInput && lonInput) {
      latInput.value = e.lngLat.lat.toFixed(4);
      lonInput.value = e.lngLat.lng.toFixed(4);
    }
  });

  window.addEventListener('omn-theme-change', function (ev) {
    try {
      var proj = typeof map.getProjection === 'function' ? map.getProjection() : null;
      if (proj && proj.type) activeProjection = proj.type;
    } catch (e) {}
    var nextDark = ev && ev.detail ? ev.detail.theme === 'dark' : isDark();
    map.setStyle(nextDark ? DARK_STYLE : LIGHT_STYLE);
  });

  document.querySelectorAll('.chip[data-network]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('.chip[data-network]').forEach(function (b) { b.classList.remove('active'); });
      btn.classList.add('active');
      currentNetwork = btn.getAttribute('data-network') || 'smartphone';
      var noteEl = document.getElementById('network-note');
      if (noteEl) {
        noteEl.style.display = (currentNetwork === 'ltem' || currentNetwork === 'all') ? 'block' : 'none';
      }
      loadViewportTiles();
    });
  });

  document.querySelectorAll('.chip[data-region]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('.chip[data-region]').forEach(function (b) { b.classList.remove('active'); });
      btn.classList.add('active');
      var key = btn.getAttribute('data-region') || 'global';
      var r = REGIONS[key] || REGIONS.global;
      map.flyTo({ center: r.center, zoom: r.zoom, essential: true });
    });
  });

  document.getElementById('carrier-filter')?.addEventListener('change', function () {
    currentCarrier = this.value || 'all';
    loadViewportTiles();
  });

  var spotCarrierSel = document.getElementById('spot-carrier');
  var spotCarrierCustomWrap = document.getElementById('spot-carrier-custom-wrap');
  spotCarrierSel?.addEventListener('change', function () {
    if (spotCarrierCustomWrap) {
      spotCarrierCustomWrap.style.display = this.value === '__custom__' ? 'block' : 'none';
    }
  });

  async function refreshContributors() {
    try {
      var res = await fetch('/api/v1/contributors');
      if (!res.ok) return;
      var data = await res.json();
      var tbody = document.getElementById('contributors-tbody');
      if (!tbody || !Array.isArray(data.contributors)) return;
      tbody.innerHTML = data.contributors.map(function (c) {
        var name = c.websiteUrl ? '<a href="' + encodeURI(c.websiteUrl) + '" target="_blank" rel="noopener">' + escapeHtml(c.name) + '</a>' : escapeHtml(c.name);
        return '<tr><td>' + name + ' <span class="mono muted" style="font-size:12px;">' + escapeHtml(c.id) + '</span></td>'
          + '<td><span class="kind-tag">' + escapeHtml(c.kind) + '</span></td>'
          + '<td class="num mono">' + Number(c.cellCount || 0).toLocaleString() + '</td>'
          + '<td class="num mono">' + Number(c.sampleCount || 0).toLocaleString() + '</td>'
          + '<td class="mono muted">' + escapeHtml(c.lastObservedDate || '—') + '</td></tr>';
      }).join('');
    } catch (e) {}
  }

  var spotForm = document.getElementById('spot-form');
  spotForm?.addEventListener('submit', async function (ev) {
    ev.preventDefault();
    var msg = document.getElementById('spot-msg');
    if (msg) { msg.className = 'msg'; msg.textContent = '...'; }
    var selectedCarrier = document.getElementById('spot-carrier').value;
    var carrierVal = selectedCarrier === '__custom__'
      ? (document.getElementById('spot-carrier-custom').value || '').trim() || 'unknown'
      : selectedCarrier;
    var payload = {
      lat: Number(document.getElementById('spot-lat').value),
      lon: Number(document.getElementById('spot-lon').value),
      carrier: carrierVal,
      status: document.getElementById('spot-status').value
    };
    try {
      var res = await fetch('/api/v1/signal/spot-report', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      var out = await res.json();
      if (!res.ok) throw new Error(out.error || 'Error');
      if (msg) { msg.className = 'msg msg-ok'; msg.textContent = 'Recorded: ' + (out.cellId || 'ok'); }
      loadViewportTiles();
      refreshContributors();
    } catch (err) {
      if (msg) { msg.className = 'msg msg-err'; msg.textContent = err.message || 'Failed'; }
    }
  });

  var applyForm = document.getElementById('apply-form');
  applyForm?.addEventListener('submit', async function (ev) {
    ev.preventDefault();
    var msg = document.getElementById('apply-msg');
    if (msg) { msg.className = 'msg'; msg.textContent = '...'; }
    var payload = {
      orgName: document.getElementById('app-org').value,
      kind: document.getElementById('app-kind').value,
      contactEmail: document.getElementById('app-email').value,
      websiteUrl: document.getElementById('app-url').value || undefined,
      feedUrl: document.getElementById('app-feed').value || undefined,
      message: document.getElementById('app-note').value || undefined
    };
    try {
      var res = await fetch('/api/v1/contributors/apply', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload)
      });
      var out = await res.json();
      if (!res.ok) throw new Error(out.error || 'Error');
      if (msg) { msg.className = 'msg msg-ok'; msg.textContent = 'Application received (#' + out.id + ').'; }
      applyForm.reset();
    } catch (err) {
      if (msg) { msg.className = 'msg msg-err'; msg.textContent = err.message || 'Failed'; }
    }
  });
})();
