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
  var INITIAL_ZOOM = 1.65;

  var currentCarrier = 'all';
  var currentNetwork = 'all';
  var currentRadio = 'all';
  var currentPeriod = '3y';
  var customFrom = '';
  var customTo = '';
  var currentBasemap = 'topo';
  var activeProjection = 'globe';
  var tileRevision = 0;
  var clickSeq = 0;

  function formatYearMonth(date) {
    return date.getFullYear() + '-' + String(date.getMonth() + 1).padStart(2, '0');
  }

  function periodQueryParams() {
    if (currentPeriod === 'custom') {
      var parts = [];
      if (/^\d{4}-\d{2}$/.test(customFrom)) parts.push('from=' + encodeURIComponent(customFrom));
      if (/^\d{4}-\d{2}$/.test(customTo)) parts.push('to=' + encodeURIComponent(customTo));
      return parts.length ? '&' + parts.join('&') : '';
    }
    return currentPeriod && currentPeriod !== 'all' ? '&period=' + encodeURIComponent(currentPeriod) : '&period=all';
  }

  function syncDownloadLinks() {
    var pq = periodQueryParams();
    var geo = document.getElementById('dl-geojson');
    var ndj = document.getElementById('dl-ndjson');
    if (geo) geo.setAttribute('href', '/api/v1/signal.geojson?download=1' + pq);
    if (ndj) ndj.setAttribute('href', '/api/v1/signal.ndjson?download=1' + pq);
  }

  function omsPngTileUrl() {
    var qs = '?s=6&carrier=' + encodeURIComponent(currentCarrier)
      + '&network=' + encodeURIComponent(currentNetwork)
      + '&radio=' + encodeURIComponent(currentRadio)
      + periodQueryParams()
      + (tileRevision > 0 ? '&v=' + tileRevision : '');
    return window.location.origin + '/api/v1/oms/tiles/{z}/{x}/{y}.png' + qs;
  }

  var demSource = null;
  if (typeof mlcontour !== 'undefined' && mlcontour.DemSource) {
    try {
      demSource = new mlcontour.DemSource({
        url: 'https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png',
        encoding: 'terrarium',
        maxzoom: 13,
        worker: true,
        cacheSize: 100,
        timeoutMs: 10000
      });
      demSource.setupMaplibre(maplibregl);
    } catch (e) {
      demSource = null;
    }
  }

  function isDark() {
    return document.documentElement.dataset.theme === 'dark';
  }

  function styleForBasemap(basemap, dark) {
    if (basemap === 'opentopomap') {
      return {
        version: 8,
        glyphs: 'https://tiles.openfreemap.org/fonts/{fontstack}/{range}.pbf',
        sources: {
          opentopomap: {
            type: 'raster',
            tiles: ['https://tile.opentopomap.org/{z}/{x}/{y}.png'],
            tileSize: 256,
            maxzoom: 17,
            attribution: 'Map data: &copy; OpenStreetMap contributors, SRTM | Map style: &copy; OpenTopoMap (CC-BY-SA)'
          }
        },
        layers: [
          {
            id: 'opentopomap',
            type: 'raster',
            source: 'opentopomap',
            paint: dark ? { 'raster-brightness-max': 0.72, 'raster-saturation': -0.15 } : {}
          }
        ]
      };
    }
    return dark ? DARK_STYLE : LIGHT_STYLE;
  }

  var map = new maplibregl.Map({
    container: 'oms-map',
    style: styleForBasemap(currentBasemap, isDark()),
    center: initialCenter,
    zoom: INITIAL_ZOOM,
    maxPitch: 75,
    attributionControl: false
  });
  var attribCtrl = new maplibregl.AttributionControl({
    compact: true,
    customAttribution: '<a href="https://openmountain.org/signal" target="_blank" rel="noopener">© Open Mountain Signal</a>'
  });
  map.addControl(attribCtrl, 'bottom-right');
  var attribInitExpanded = false;
  function expandAttributionOnce() {
    if (attribInitExpanded) return;
    var el = map.getContainer().querySelector('.maplibregl-ctrl-attrib');
    if (!el) return;
    attribInitExpanded = true;
    el.classList.add('maplibregl-compact-show');
    if (el.tagName === 'DETAILS') {
      el.open = true;
    } else {
      el.setAttribute('open', '');
    }
  }
  requestAnimationFrame(expandAttributionOnce);
  map.addControl(new maplibregl.NavigationControl({ visualizePitch: true }), 'top-right');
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

  function findFirstLabelLayerAfterGeometry() {
    var styleLayers = (map.getStyle() && map.getStyle().layers) || [];
    var lastGeomIdx = -1;
    for (var i = 0; i < styleLayers.length; i += 1) {
      var l = styleLayers[i];
      if (!l) continue;
      if (l.id && l.id.indexOf('oms-') === 0) continue;
      if (l.type !== 'symbol') {
        lastGeomIdx = i;
      }
    }
    for (var j = lastGeomIdx + 1; j < styleLayers.length; j += 1) {
      if (styleLayers[j] && styleLayers[j].type === 'symbol') {
        return styleLayers[j].id;
      }
    }
    return undefined;
  }

  function ensureTerrainDemSource() {
    if (!demSource) return;
    try {
      if (!map.getSource('oms-terrain-dem')) {
        map.addSource('oms-terrain-dem', {
          type: 'raster-dem',
          tiles: [demSource.sharedDemProtocolUrl],
          encoding: 'terrarium',
          tileSize: 256,
          maxzoom: 13
        });
      }
    } catch (e) {}
  }

  function syncTerrainForPitch() {
    if (!demSource || !map.getSource('oms-terrain-dem') || typeof map.setTerrain !== 'function') return;
    var shouldEnable = map.getPitch() >= 5 && map.getZoom() >= 6;
    var active = !!(typeof map.getTerrain === 'function' && map.getTerrain());
    if (shouldEnable && !active) {
      try { map.setTerrain({ source: 'oms-terrain-dem', exaggeration: 1.25 }); } catch (e) {}
    } else if (!shouldEnable && active) {
      try { map.setTerrain(null); } catch (e) {}
    }
  }

  function ensureTopoOverlays() {
    if (currentBasemap !== 'topo') return;
    var dark = isDark();
    var beforeRoad = map.getLayer('road_service_track') ? 'road_service_track' : undefined;
    var firstSymbol = findFirstLabelLayerAfterGeometry();

    if (demSource) {
      try {
        if (!map.getSource('oms-dem')) {
          map.addSource('oms-dem', {
            type: 'raster-dem',
            tiles: [demSource.sharedDemProtocolUrl],
            encoding: 'terrarium',
            tileSize: 256,
            maxzoom: 13
          });
        }
        if (!map.getLayer('oms-hillshade')) {
          map.addLayer(
            {
              id: 'oms-hillshade',
              type: 'hillshade',
              source: 'oms-dem',
              paint: {
                'hillshade-exaggeration': dark ? 0.35 : 0.45,
                'hillshade-shadow-color': dark ? '#000000' : '#4a5568',
                'hillshade-highlight-color': dark ? '#525252' : '#ffffff',
                'hillshade-accent-color': dark ? '#262626' : '#8b9d83'
              }
            },
            beforeRoad
          );
        }
      } catch (e) {}

      try {
        if (!map.getSource('oms-contours')) {
          map.addSource('oms-contours', {
            type: 'vector',
            tiles: [
              demSource.contourProtocolUrl({
                multiplier: 1,
                thresholds: {
                  10: [200, 1000],
                  11: [100, 500],
                  12: [50, 200],
                  13: [20, 100],
                  14: [10, 50]
                },
                contourLayer: 'contours',
                elevationKey: 'ele',
                levelKey: 'level',
                extent: 4096,
                buffer: 1
              })
            ],
            maxzoom: 15
          });
        }
        if (!map.getLayer('oms-contour-lines')) {
          map.addLayer(
            {
              id: 'oms-contour-lines',
              type: 'line',
              source: 'oms-contours',
              'source-layer': 'contours',
              minzoom: 10,
              paint: {
                'line-color': dark ? 'rgba(205, 190, 165, 0.28)' : 'rgba(120, 88, 52, 0.42)',
                'line-width': ['match', ['get', 'level'], 1, 1.15, 0.55]
              }
            },
            beforeRoad
          );
        }
        if (!map.getLayer('oms-contour-labels')) {
          map.addLayer({
            id: 'oms-contour-labels',
            type: 'symbol',
            source: 'oms-contours',
            'source-layer': 'contours',
            minzoom: 11,
            filter: ['>', ['get', 'level'], 0],
            layout: {
              'symbol-placement': 'line',
              'text-size': 10,
              'text-field': ['concat', ['number-format', ['get', 'ele'], {}], 'm'],
              'text-font': ['Noto Sans Bold']
            },
            paint: {
              'text-color': dark ? '#d6ccb8' : '#6b4e2e',
              'text-halo-color': dark ? 'rgba(12, 12, 12, 0.85)' : 'rgba(255, 255, 255, 0.85)',
              'text-halo-width': 1.2
            }
          });
        }
      } catch (e) {}
    }

    if (map.getSource('openmaptiles')) {
      try {
        if (!map.getLayer('oms-trails-track')) {
          map.addLayer(
            {
              id: 'oms-trails-track',
              type: 'line',
              source: 'openmaptiles',
              'source-layer': 'transportation',
              minzoom: 10,
              filter: [
                'all',
                ['==', ['get', 'class'], 'track'],
                ['match', ['geometry-type'], ['LineString', 'MultiLineString'], true, false]
              ],
              paint: {
                'line-color': dark ? '#d4a373' : '#8a5a2b',
                'line-width': ['interpolate', ['linear'], ['zoom'], 10, 0.9, 14, 1.8],
                'line-dasharray': [4, 2],
                'line-opacity': 0.88
              }
            },
            firstSymbol
          );
        }
        if (!map.getLayer('oms-trails-path-casing')) {
          map.addLayer(
            {
              id: 'oms-trails-path-casing',
              type: 'line',
              source: 'openmaptiles',
              'source-layer': 'transportation',
              minzoom: 10,
              filter: [
                'all',
                ['==', ['get', 'class'], 'path'],
                ['match', ['geometry-type'], ['LineString', 'MultiLineString'], true, false]
              ],
              paint: {
                'line-color': dark ? 'rgba(12, 12, 12, 0.75)' : 'rgba(255, 255, 255, 0.82)',
                'line-width': ['interpolate', ['linear'], ['zoom'], 10, 2.2, 14, 3.6],
                'line-opacity': 0.9
              }
            },
            firstSymbol
          );
        }
        if (!map.getLayer('oms-trails-path')) {
          map.addLayer(
            {
              id: 'oms-trails-path',
              type: 'line',
              source: 'openmaptiles',
              'source-layer': 'transportation',
              minzoom: 10,
              filter: [
                'all',
                ['==', ['get', 'class'], 'path'],
                ['match', ['geometry-type'], ['LineString', 'MultiLineString'], true, false]
              ],
              paint: {
                'line-color': dark ? '#fbbf24' : '#9a3412',
                'line-width': ['interpolate', ['linear'], ['zoom'], 10, 1.1, 14, 2.1],
                'line-dasharray': [3, 2],
                'line-opacity': 0.95
              }
            },
            firstSymbol
          );
        }
      } catch (e) {}
    }
  }

  function ensureOmsLayers() {
    var src = map.getSource('oms-coverage');
    if (src) {
      refreshOmsSource();
      return;
    }
    map.addSource('oms-coverage', {
      type: 'raster',
      tiles: [omsPngTileUrl()],
      tileSize: 256,
      minzoom: 0,
      maxzoom: 16
    });
    var dark = isDark();
    var opacity = currentBasemap === 'opentopomap'
      ? (dark ? 0.96 : 0.90)
      : (dark ? 1.0 : 0.96);
    // Trails were inserted before firstLabelAfterGeom, so placing coverage right before
    // it renders: terrain, buildings & trails < coverage < POI/place/elevation labels.
    var beforeId = currentBasemap === 'opentopomap' ? undefined : findFirstLabelLayerAfterGeometry();
    map.addLayer(
      {
        id: 'oms-coverage-raster',
        type: 'raster',
        source: 'oms-coverage',
        paint: {
          'raster-opacity': opacity,
          'raster-fade-duration': 100
        }
      },
      beforeId
    );
  }

  function refreshOmsSource() {
    var src = map.getSource('oms-coverage');
    if (src && typeof src.setTiles === 'function') {
      src.setTiles([omsPngTileUrl()]);
    } else if (map.isStyleLoaded()) {
      try {
        if (map.getLayer('oms-coverage-raster')) map.removeLayer('oms-coverage-raster');
        if (map.getSource('oms-coverage')) map.removeSource('oms-coverage');
      } catch (e) {}
      ensureOmsLayers();
    }
    refreshStats();
  }

  async function refreshStats() {
    var cc = document.getElementById('map-cell-count');
    var fcc = document.getElementById('map-fs-cell-count');
    var sc = document.getElementById('map-sample-count');
    var pq = periodQueryParams();
    if (currentRadio !== 'all' && currentRadio !== 'ltem') {
      try {
        var qs = '?carrier=' + encodeURIComponent(currentCarrier)
          + '&network=' + encodeURIComponent(currentNetwork)
          + '&radio=' + encodeURIComponent(currentRadio)
          + pq
          + '&limit=10000';
        var r = await fetch('/api/v1/signal.geojson' + qs);
        if (!r.ok) return;
        var data = await r.json();
        var sum = data && data.summary;
        if (sum) {
          var formatted = Number(sum.totalCells || 0).toLocaleString();
          if (cc) cc.textContent = formatted;
          if (fcc) fcc.textContent = formatted;
          if (sc) sc.textContent = Number(sum.totalSamples || 0).toLocaleString();
        }
      } catch (e) {}
      return;
    }
    try {
      var res = await fetch('/api/v1/stats?' + pq.slice(1));
      if (!res.ok) return;
      var s = await res.json();
      var cells = s.totalCells || 0;
      var samples = s.totalSamples || 0;
      if (currentRadio === 'ltem' || currentNetwork === 'ltem') {
        if (typeof s.ltemCells === 'number') {
          cells = s.ltemCells;
          samples = s.ltemSamples || 0;
        }
      } else if (currentNetwork === 'smartphone' && typeof s.smartphoneCells === 'number') {
        cells = s.smartphoneCells;
        samples = s.smartphoneSamples || 0;
      }
      var formattedCells = Number(cells).toLocaleString();
      if (cc) cc.textContent = formattedCells;
      if (fcc) fcc.textContent = formattedCells;
      if (sc) sc.textContent = Number(samples).toLocaleString();
    } catch (e) {}
  }

  function loadViewportTiles() {
    refreshOmsSource();
  }

  map.on('style.load', function () {
    applySkyAndProjection();
    ensureTerrainDemSource();
    ensureTopoOverlays();
    ensureOmsLayers();
    syncTerrainForPitch();
  });

  map.on('pitch', syncTerrainForPitch);
  map.on('zoomend', syncTerrainForPitch);
  map.on('load', function () {
    expandAttributionOnce();
    refreshStats();
  });

  // Fullscreen map mode (true 100% map on mobile & desktop, collapsible filter drawer)
  var mapShell = document.getElementById('oms-map-shell');
  var fsBtn = document.getElementById('map-fullscreen-btn');
  var fsCloseBtn = document.getElementById('map-fs-close-btn');
  var fsFilterBtn = document.getElementById('map-fs-filter-btn');
  var fsOpenLabel = cfg.fsOpenLabel || 'Fullscreen';
  var fsCloseLabel = cfg.fsCloseLabel || 'Exit';

  function setFiltersDrawerOpen(open) {
    if (!mapShell) return;
    mapShell.classList.toggle('filters-open', open);
    if (fsFilterBtn) fsFilterBtn.setAttribute('aria-expanded', open ? 'true' : 'false');
  }

  function setMapFullscreen(enabled) {
    if (!mapShell) return;
    mapShell.classList.toggle('is-fullscreen', enabled);
    document.body.classList.toggle('oms-map-fullscreen', enabled);
    if (!enabled) setFiltersDrawerOpen(false);
    if (fsBtn) {
      fsBtn.setAttribute('aria-pressed', enabled ? 'true' : 'false');
      fsBtn.textContent = enabled ? fsCloseLabel : fsOpenLabel;
    }
    try { map.resize(); } catch (e) {}
    requestAnimationFrame(function () {
      try { map.resize(); } catch (e) {}
      setTimeout(function () { try { map.resize(); } catch (e) {} }, 120);
    });
  }

  fsBtn?.addEventListener('click', function () {
    var active = !!(mapShell && mapShell.classList.contains('is-fullscreen'));
    setMapFullscreen(!active);
  });

  fsCloseBtn?.addEventListener('click', function () {
    setMapFullscreen(false);
  });

  fsFilterBtn?.addEventListener('click', function () {
    var open = !!(mapShell && mapShell.classList.contains('filters-open'));
    setFiltersDrawerOpen(!open);
  });

  window.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape' && mapShell && mapShell.classList.contains('is-fullscreen')) {
      if (mapShell.classList.contains('filters-open')) {
        setFiltersDrawerOpen(false);
      } else {
        setMapFullscreen(false);
      }
    }
  });

  function showCellPopup(lngLat, f) {
    var p = (f && f.properties) || {};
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
    new maplibregl.Popup().setLngLat(lngLat).setHTML(html).addTo(map);
  }

  map.on('click', async function (e) {
    var latInput = document.getElementById('spot-lat');
    var lonInput = document.getElementById('spot-lon');
    if (latInput && lonInput) {
      latInput.value = e.lngLat.lat.toFixed(4);
      lonInput.value = e.lngLat.lng.toFixed(4);
    }

    var seq = (clickSeq += 1);
    var z = map.getZoom();
    var pxPerDeg = (512 * Math.pow(2, z)) / 360;
    var dLon = Math.max(0.0003, Math.min(14 / pxPerDeg, 0.75));
    var cosLat = Math.max(0.2, Math.cos((e.lngLat.lat * Math.PI) / 180));
    var dLat = Math.max(0.0003, Math.min(dLon * cosLat, 0.75));
    var minLon = Math.max(-180, e.lngLat.lng - dLon).toFixed(6);
    var maxLon = Math.min(180, e.lngLat.lng + dLon).toFixed(6);
    var minLat = Math.max(-85.05, e.lngLat.lat - dLat).toFixed(6);
    var maxLat = Math.min(85.05, e.lngLat.lat + dLat).toFixed(6);

    try {
      var url = '/api/v1/signal.geojson?bbox=' + encodeURIComponent(minLon + ',' + minLat + ',' + maxLon + ',' + maxLat)
        + '&carrier=' + encodeURIComponent(currentCarrier)
        + '&network=' + encodeURIComponent(currentNetwork)
        + '&radio=' + encodeURIComponent(currentRadio)
        + periodQueryParams()
        + '&limit=25';
      var res = await fetch(url);
      if (!res.ok || seq !== clickSeq) return;
      var data = await res.json();
      if (seq !== clickSeq || !data || !Array.isArray(data.features) || data.features.length === 0) return;

      var best = null;
      var bestDist = Infinity;
      for (var i = 0; i < data.features.length; i += 1) {
        var f = data.features[i];
        var coords = f && f.geometry && f.geometry.coordinates;
        if (!Array.isArray(coords) || coords.length < 2) continue;
        var dx = coords[0] - e.lngLat.lng;
        var dy = coords[1] - e.lngLat.lat;
        var d2 = dx * dx + dy * dy;
        if (d2 < bestDist) {
          bestDist = d2;
          best = f;
        }
      }
      if (best) {
        showCellPopup(e.lngLat, best);
      }
    } catch (err) {}
  });

  window.addEventListener('omn-theme-change', function (ev) {
    try {
      var proj = typeof map.getProjection === 'function' ? map.getProjection() : null;
      if (proj && proj.type) activeProjection = proj.type;
    } catch (e) {}
    var nextDark = ev && ev.detail ? ev.detail.theme === 'dark' : isDark();
    map.setStyle(styleForBasemap(currentBasemap, nextDark));
  });

  function syncNetworkNoteAndControls() {
    document.querySelectorAll('.chip[data-network]').forEach(function (b) {
      b.classList.toggle('active', (b.getAttribute('data-network') || 'all') === currentNetwork);
    });
    var radioSel = document.getElementById('radio-filter');
    if (radioSel && radioSel.value !== currentRadio) {
      radioSel.value = currentRadio;
    }
    var noteEl = document.getElementById('network-note');
    if (noteEl) {
      var showNote = currentNetwork === 'ltem' || currentNetwork === 'all' || currentRadio === 'ltem';
      noteEl.style.display = showNote ? 'block' : 'none';
    }
  }

  document.querySelectorAll('.chip[data-network]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      currentNetwork = btn.getAttribute('data-network') || 'all';
      if (currentNetwork === 'smartphone' && currentRadio === 'ltem') {
        currentRadio = 'all';
      } else if (currentNetwork === 'ltem' && (currentRadio === '5g' || currentRadio === 'lte' || currentRadio === '3g')) {
        currentRadio = 'all';
      }
      syncNetworkNoteAndControls();
      loadViewportTiles();
    });
  });

  document.getElementById('radio-filter')?.addEventListener('change', function () {
    currentRadio = this.value || 'all';
    if (currentRadio === 'ltem' && currentNetwork === 'smartphone') {
      currentNetwork = 'all';
    } else if ((currentRadio === '5g' || currentRadio === 'lte' || currentRadio === '3g') && currentNetwork === 'ltem') {
      currentNetwork = 'smartphone';
    }
    syncNetworkNoteAndControls();
    loadViewportTiles();
  });

  document.querySelectorAll('.chip[data-basemap]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('.chip[data-basemap]').forEach(function (b) { b.classList.remove('active'); });
      btn.classList.add('active');
      currentBasemap = btn.getAttribute('data-basemap') || 'topo';
      try {
        var proj = typeof map.getProjection === 'function' ? map.getProjection() : null;
        if (proj && proj.type) activeProjection = proj.type;
      } catch (e) {}
      map.setStyle(styleForBasemap(currentBasemap, isDark()));
    });
  });

  document.getElementById('carrier-filter')?.addEventListener('change', function () {
    currentCarrier = this.value || 'all';
    loadViewportTiles();
  });

  var periodCustomWrap = document.getElementById('period-custom-wrap');
  var periodFromEl = document.getElementById('period-from');
  var periodToEl = document.getElementById('period-to');
  document.querySelectorAll('.chip[data-period]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      currentPeriod = btn.getAttribute('data-period') || '3y';
      document.querySelectorAll('.chip[data-period]').forEach(function (b) {
        b.classList.toggle('active', b === btn);
      });
      if (currentPeriod === 'custom') {
        if (periodCustomWrap) periodCustomWrap.style.display = 'flex';
        if (periodFromEl && !periodFromEl.value) {
          var d = new Date();
          d.setMonth(d.getMonth() - 35);
          periodFromEl.value = formatYearMonth(d);
          customFrom = periodFromEl.value;
        }
        if (periodToEl && !periodToEl.value) {
          periodToEl.value = formatYearMonth(new Date());
          customTo = periodToEl.value;
        }
      } else if (periodCustomWrap) {
        periodCustomWrap.style.display = 'none';
      }
      syncDownloadLinks();
      loadViewportTiles();
    });
  });
  periodFromEl?.addEventListener('change', function () {
    customFrom = this.value || '';
    if (currentPeriod === 'custom') {
      syncDownloadLinks();
      loadViewportTiles();
    }
  });
  periodToEl?.addEventListener('change', function () {
    customTo = this.value || '';
    if (currentPeriod === 'custom') {
      syncDownloadLinks();
      loadViewportTiles();
    }
  });
  syncDownloadLinks();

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
        var lastCell;
        if (c.lastUpdatedAt) {
          var formatted = window.__omnFormatLocalTime ? window.__omnFormatLocalTime(c.lastUpdatedAt, 'compact') : null;
          var label = formatted || c.lastObservedDate || c.lastUpdatedAt.slice(0, 10);
          lastCell = '<time data-local-time="' + escapeHtml(c.lastUpdatedAt) + '" data-local-time-mode="compact" datetime="' + escapeHtml(c.lastUpdatedAt) + '" title="UTC: ' + escapeHtml(c.lastUpdatedAt) + '">' + escapeHtml(label) + '</time>';
        } else {
          lastCell = escapeHtml(c.lastObservedDate || '—');
        }
        return '<tr><td>' + name + ' <span class="mono muted" style="font-size:12px;">' + escapeHtml(c.id) + '</span></td>'
          + '<td><span class="kind-tag">' + escapeHtml(c.kind) + '</span></td>'
          + '<td class="num mono">' + Number(c.cellCount || 0).toLocaleString() + '</td>'
          + '<td class="num mono">' + Number(c.sampleCount || 0).toLocaleString() + '</td>'
          + '<td class="mono muted">' + lastCell + '</td></tr>';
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
      tileRevision += 1;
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
