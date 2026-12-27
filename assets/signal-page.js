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
  var currentNetwork = 'all';
  var currentRadio = 'all';
  var currentBasemap = 'topo';
  var currentViz = 'mesh';
  var activeProjection = 'globe';
  var tileRevision = 0;

  var OMS_LAYER_IDS = [
    'oms-mesh-globe',
    'oms-mesh-fill',
    'oms-surface-outer',
    'oms-surface-core',
    'oms-dots-circles'
  ];
  var OMS_INTERACTIVE_LAYERS = [
    'oms-mesh-fill',
    'oms-mesh-globe',
    'oms-surface-core',
    'oms-dots-circles'
  ];

  function signalColorExpr() {
    return [
      'case',
      ['==', ['get', 'status'], 'offline'], '#dc2626',
      ['all', ['==', ['get', 'status'], 'weak'], ['<', ['coalesce', ['get', 'reachableRate'], 1], 0.5]], '#ea580c',
      ['==', ['get', 'status'], 'weak'], '#eab308',
      [
        'all',
        ['==', ['get', 'status'], 'good'],
        [
          'any',
          ['all', ['has', 'avgDbm'], ['>=', ['get', 'avgDbm'], -85]],
          ['all', ['has', 'avgLevel'], ['>=', ['get', 'avgLevel'], 3.5]]
        ]
      ], '#15803d',
      ['==', ['get', 'status'], 'good'], '#22c55e',
      '#737373'
    ];
  }

  function statusSortKeyExpr() {
    return [
      'match', ['get', 'status'],
      'offline', 3,
      'weak', 2,
      'good', 1,
      0
    ];
  }

  function applyVizVisibility() {
    var modeMap = {
      'oms-mesh-globe': currentViz === 'mesh' ? 'visible' : 'none',
      'oms-mesh-fill': currentViz === 'mesh' ? 'visible' : 'none',
      'oms-surface-outer': currentViz === 'surface' ? 'visible' : 'none',
      'oms-surface-core': currentViz === 'surface' ? 'visible' : 'none',
      'oms-dots-circles': currentViz === 'dots' ? 'visible' : 'none'
    };
    OMS_LAYER_IDS.forEach(function (id) {
      if (map.getLayer(id)) {
        try { map.setLayoutProperty(id, 'visibility', modeMap[id]); } catch (e) {}
      }
    });
  }

  function omsTileUrl() {
    var qs = '?s=2&carrier=' + encodeURIComponent(currentCarrier)
      + '&network=' + encodeURIComponent(currentNetwork)
      + '&radio=' + encodeURIComponent(currentRadio)
      + (tileRevision > 0 ? '&v=' + tileRevision : '');
    return window.location.origin + '/api/v1/oms/tiles/{z}/{x}/{y}.mvt' + qs;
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

  function ensureTopoOverlays() {
    if (currentBasemap !== 'topo') return;
    var dark = isDark();
    var beforeRoad = map.getLayer('road_service_track') ? 'road_service_track' : undefined;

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
          map.addLayer({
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
          });
        }
        if (!map.getLayer('oms-trails-path-casing')) {
          map.addLayer({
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
          });
        }
        if (!map.getLayer('oms-trails-path')) {
          map.addLayer({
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
          });
        }
      } catch (e) {}
    }
  }

  function ensureOmsLayers() {
    var src = map.getSource('oms-cells');
    if (src) {
      refreshOmsSource();
      return;
    }
    map.addSource('oms-cells', {
      type: 'vector',
      tiles: [omsTileUrl()],
      minzoom: 0,
      maxzoom: 15
    });
    var colorExpr = signalColorExpr();
    var sortExpr = statusSortKeyExpr();
    var dark = isDark();

    // 1. Mesh mode (borderless dot on globe z0..4, non-overlapping grid squares z5+)
    map.addLayer({
      id: 'oms-mesh-globe',
      type: 'circle',
      source: 'oms-cells',
      'source-layer': 'oms',
      maxzoom: 5,
      layout: {
        'circle-sort-key': sortExpr
      },
      paint: {
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 0, 3.5, 4, 5.5],
        'circle-color': colorExpr,
        'circle-opacity': 0.85
      }
    });
    map.addLayer({
      id: 'oms-mesh-fill',
      type: 'fill',
      source: 'oms-cells',
      'source-layer': 'oms_grid',
      minzoom: 5,
      paint: {
        'fill-color': colorExpr,
        'fill-opacity': dark ? 0.65 : 0.58,
        'fill-antialias': false
      }
    });

    // 2. Coverage Surface mode (smooth soft-merged signal field)
    map.addLayer({
      id: 'oms-surface-outer',
      type: 'circle',
      source: 'oms-cells',
      'source-layer': 'oms',
      layout: {
        'circle-sort-key': sortExpr
      },
      paint: {
        'circle-color': colorExpr,
        'circle-blur': 0.9,
        'circle-opacity': dark ? 0.36 : 0.32,
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 5, 5, 8, 8, 11, 11, 13, 14, 15, 17, 24]
      }
    });
    map.addLayer({
      id: 'oms-surface-core',
      type: 'circle',
      source: 'oms-cells',
      'source-layer': 'oms',
      layout: {
        'circle-sort-key': sortExpr
      },
      paint: {
        'circle-color': colorExpr,
        'circle-blur': 0.45,
        'circle-opacity': dark ? 0.58 : 0.52,
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 3, 5, 4.5, 8, 6.5, 11, 7.5, 14, 9, 17, 14]
      }
    });

    // 3. Micro-Dots mode (borderless precision points, offline rendered on top)
    map.addLayer({
      id: 'oms-dots-circles',
      type: 'circle',
      source: 'oms-cells',
      'source-layer': 'oms',
      layout: {
        'circle-sort-key': sortExpr
      },
      paint: {
        'circle-color': colorExpr,
        'circle-radius': ['interpolate', ['linear'], ['zoom'], 1, 2.2, 5, 2.5, 8, 2.8, 11, 3.3, 14, 4.2, 17, 6.5],
        'circle-opacity': 0.82,
        'circle-stroke-width': ['interpolate', ['linear'], ['zoom'], 15, 0, 16, 0.7],
        'circle-stroke-color': dark ? '#0c0c0c' : '#ffffff'
      }
    });

    applyVizVisibility();
  }

  function refreshOmsSource() {
    var src = map.getSource('oms-cells');
    if (src && typeof src.setTiles === 'function') {
      src.setTiles([omsTileUrl()]);
    } else if (map.isStyleLoaded()) {
      try {
        OMS_LAYER_IDS.forEach(function (id) {
          if (map.getLayer(id)) map.removeLayer(id);
        });
        if (map.getSource('oms-cells')) map.removeSource('oms-cells');
      } catch (e) {}
      ensureOmsLayers();
    }
    refreshStats();
  }

  async function refreshStats() {
    var cc = document.getElementById('map-cell-count');
    var sc = document.getElementById('map-sample-count');
    if (currentRadio !== 'all') {
      map.once('idle', function () {
        if (currentRadio === 'all') return;
        var seen = {};
        var count = 0;
        var sumSamples = 0;
        var activeLayers = OMS_INTERACTIVE_LAYERS.filter(function (id) {
          return map.getLayer(id) && map.getLayoutProperty(id, 'visibility') !== 'none';
        });
        var feats = activeLayers.length > 0 ? (map.queryRenderedFeatures({ layers: activeLayers }) || []) : [];
        feats.forEach(function (f) {
          var p = f && f.properties;
          if (!p) return;
          var key = p.id || (f.geometry && f.geometry.coordinates && f.geometry.coordinates.join(':'));
          if (key && seen[key]) return;
          if (key) seen[key] = true;
          count += 1;
          sumSamples += Number(p.sampleCount || 0);
        });
        if (cc) cc.textContent = Number(count).toLocaleString();
        if (sc) sc.textContent = Number(sumSamples).toLocaleString();
      });
      return;
    }
    try {
      var res = await fetch('/api/v1/stats');
      if (!res.ok) return;
      var s = await res.json();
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

  function loadViewportTiles() {
    refreshOmsSource();
  }

  map.on('style.load', function () {
    applySkyAndProjection();
    ensureTopoOverlays();
    ensureOmsLayers();
  });

  map.on('load', refreshStats);

  // Fullscreen map mode (desktop & iOS Safari compatible)
  var mapShell = document.getElementById('oms-map-shell');
  var fsBtn = document.getElementById('map-fullscreen-btn');
  var fsOpenLabel = cfg.fsOpenLabel || 'Fullscreen';
  var fsCloseLabel = cfg.fsCloseLabel || 'Exit';

  function setMapFullscreen(enabled) {
    if (!mapShell) return;
    mapShell.classList.toggle('is-fullscreen', enabled);
    document.body.classList.toggle('oms-map-fullscreen', enabled);
    if (fsBtn) {
      fsBtn.setAttribute('aria-pressed', enabled ? 'true' : 'false');
      fsBtn.textContent = enabled ? fsCloseLabel : fsOpenLabel;
    }
    try { map.resize(); } catch (e) {}
    requestAnimationFrame(function () {
      try { map.resize(); } catch (e) {}
    });
  }

  fsBtn?.addEventListener('click', function () {
    var active = !!(mapShell && mapShell.classList.contains('is-fullscreen'));
    setMapFullscreen(!active);
  });

  window.addEventListener('keydown', function (ev) {
    if (ev.key === 'Escape' && mapShell && mapShell.classList.contains('is-fullscreen')) {
      setMapFullscreen(false);
    }
  });

  function handleCellClick(e) {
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
  }
  OMS_INTERACTIVE_LAYERS.forEach(function (layerId) {
    map.on('click', layerId, handleCellClick);
    map.on('mouseenter', layerId, function () { map.getCanvas().style.cursor = 'pointer'; });
    map.on('mouseleave', layerId, function () { map.getCanvas().style.cursor = ''; });
  });

  document.querySelectorAll('.chip[data-viz]').forEach(function (btn) {
    btn.addEventListener('click', function () {
      document.querySelectorAll('.chip[data-viz]').forEach(function (b) { b.classList.remove('active'); });
      btn.classList.add('active');
      currentViz = btn.getAttribute('data-viz') || 'mesh';
      applyVizVisibility();
      if (currentRadio !== 'all') refreshStats();
    });
  });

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
