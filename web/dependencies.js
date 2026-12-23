(function () {
  'use strict';
  var I18N = {
    en: {
      placeholder: 'Search Kotlin libraries', search: 'Search', results: 'Results',
      platformLabel: 'Platform',
      resultsSuffix: ' results · klibs.io', searching: 'Searching klibs.io…',
      searchFailed: 'Search failed: ', noResults: 'No dependencies found',
      emptyHint: 'Enter a library name and choose a platform to get started.',
      noSelection: 'Select a result', selectHint: 'Choose a dependency to see its details.',
      copy: 'Copy coordinate', copied: 'Coordinate copied', open: 'Open on klibs.io',
      docs: 'klibs.io', version: 'Latest version', license: 'License',
      platforms: 'Platforms', description: 'Description', source: 'Source',
      unknown: 'unknown', any: 'Any'
    },
    zh: {
      placeholder: '搜索 Kotlin 依赖', search: '搜索', results: '检索结果',
      platformLabel: '支持平台',
      resultsSuffix: ' 个结果 · klibs.io', searching: '正在检索 klibs.io…',
      searchFailed: '检索失败：', noResults: '未找到依赖',
      emptyHint: '输入依赖名称并选择平台后开始检索。',
      noSelection: '选择一项结果', selectHint: '从左侧选择一个依赖以查看详情。',
      copy: '复制坐标', copied: '依赖坐标已复制', open: '在 klibs.io 中打开',
      docs: 'klibs.io', version: '最新版本', license: '许可证',
      platforms: '平台', description: '描述', source: '源码',
      unknown: '未知', any: '全部'
    }
  };
  var $ = function (id) { return document.getElementById(id); };
  var state = JSON.parse($('initial-state').textContent);
  var lang = (state.locale || 'en').toLowerCase().indexOf('zh') === 0 ? 'zh' : 'en';
  var t = I18N[lang];
  var SEARCH_DEBOUNCE_MS = 350;
  var busy = false, timer = null, toastTimer = null, lastSubmitted = null;
  function esc(value) {
    return String(value == null ? '' : value).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }
  function post(message) { openidea.postMessage(JSON.stringify(message)); }
  function platformsOf(dep) { return Object.keys(dep.targetGroups || {}); }
  function chips(values) {
    var list = values && values.length ? values.slice(0, 6) : [t.any];
    return list.map(function (value) { return '<span class="chip">' + esc(value) + '</span>'; }).join('');
  }
  function resultHtml(dep, index) {
    return '<button class="result' + (index === state.selected ? ' active' : '') + '" type="button" data-index="' + index + '">' +
      '<div class="row"><span class="group">' + esc(dep.groupId) + ':</span><span class="version">' + esc(dep.latestVersion) + '</span></div>' +
      '<div class="row"><span class="artifact">' + esc(dep.artifactId) + '</span></div>' +
      (dep.description ? '<div class="desc">' + esc(dep.description) + '</div>' : '') +
      '<div class="chips">' + chips(platformsOf(dep)) + '</div></button>';
  }
  function selectedDependency() {
    var list = state.results || [];
    if (typeof state.selected === 'number' && list[state.selected]) return list[state.selected];
    return list[0] || null;
  }
  function detailHtml() {
    var dep = selectedDependency();
    if (!dep) {
      return '<div class="empty"><div class="empty-title">' + esc(t.noSelection) + '</div>' + esc(t.selectHint) + '</div>';
    }
    var coordinate = dep.groupId + ':' + dep.artifactId + ':' + (dep.latestVersion || '');
    return '<div class="label">' + esc(t.results) + '</div>' +
      '<div class="coordinate">' + esc(coordinate) + '</div>' +
      '<div class="meta">' +
        '<div><div class="label">' + esc(t.version) + '</div><div class="value">' + esc(dep.latestVersion || t.unknown) + '</div></div>' +
        '<div><div class="label">' + esc(t.license) + '</div><div class="value">' + esc(dep.licenseName || t.unknown) + '</div></div>' +
        '<div><div class="label">' + esc(t.platforms) + '</div><div class="chips">' + chips(platformsOf(dep)) + '</div></div>' +
        '<div><div class="label">' + esc(t.source) + '</div><div class="value">' + esc(dep.scmLink || t.unknown) + '</div></div>' +
      '</div>' +
      (dep.description ? '<div class="description">' + esc(dep.description) + '</div>' : '') +
      '<div class="actions">' +
        '<button class="primary" type="button" data-action="copy">' + esc(t.copy) + '</button>' +
        '<button class="ghost" type="button" data-action="open">' + esc(t.open) + '</button>' +
      '</div>';
  }
  function renderStatus() {
    var status = $('status');
    var list = state.results || [];
    if (busy || state.status === 'loading') {
      status.innerHTML = '<span class="spinner"></span> ' + esc(t.searching);
    } else if (state.status === 'error') {
      status.innerHTML = '<span class="error">' + esc(t.searchFailed + (state.error || '')) + '</span>';
    } else {
      status.textContent = list.length + t.resultsSuffix;
    }
    $('search').disabled = busy;
    $('search').style.opacity = busy ? '.7' : '1';
  }
  function render() {
    var query = $('query'), platform = $('platform');
    query.placeholder = t.placeholder;
    query.setAttribute('aria-label', t.placeholder);
    platform.setAttribute('aria-label', t.platformLabel);
    $('platform-label').textContent = t.platformLabel;
    $('search').textContent = t.search;
    $('docs').textContent = t.docs;
    $('results-title').textContent = t.results;
    var options = state.platforms || [];
    if (platform.options.length !== options.length) {
      platform.innerHTML = options.map(function (value) {
        return '<option value="' + esc(value) + '">' + esc(value) + '</option>';
      }).join('');
    }
    if (document.activeElement !== query) query.value = state.query || '';
    if (document.activeElement !== platform) platform.value = state.platform || 'Any';
    var list = state.results || [];
    var resultsEl = $('results'), detailEl = $('detail');
    var resultsScroll = resultsEl.scrollTop, detailScroll = detailEl.scrollTop;
    resultsEl.innerHTML = list.length
      ? list.map(resultHtml).join('')
      : '<div class="empty"><div class="empty-title">' + esc(t.noResults) + '</div>' + esc(t.emptyHint) + '</div>';
    detailEl.innerHTML = detailHtml();
    resultsEl.scrollTop = resultsScroll;
    detailEl.scrollTop = detailScroll;
    $('footer').textContent = [state.query, state.platform].filter(Boolean).join(' · ') || t.docs;
    renderStatus();
  }
  function showToast(text) {
    var toast = $('toast');
    toast.textContent = text;
    toast.className = 'toast show';
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { toast.className = 'toast'; }, 1800);
  }
  function setBusy(value) { busy = value; renderStatus(); }
  function searchKey(query, platform) { return query + '\u0000' + platform; }
  function cancelPendingSearch() {
    if (timer !== null) { clearTimeout(timer); timer = null; }
  }
  // Only the last keystroke of a burst reaches the plugin; explicit actions bypass the wait.
  function submitSearch(force) {
    cancelPendingSearch();
    var key = searchKey($('query').value.trim(), $('platform').value);
    if (!force && key === lastSubmitted) return;
    lastSubmitted = key;
    setBusy(true);
    post({ op: 'search', query: $('query').value.trim(), platform: $('platform').value });
  }
  function scheduleSearch() {
    cancelPendingSearch();
    timer = setTimeout(function () { timer = null; submitSearch(false); }, SEARCH_DEBOUNCE_MS);
  }
  function select(index, reveal) {
    state.selected = index;
    render();
    if (reveal) {
      var item = $('results').querySelector('[data-index="' + index + '"]');
      if (item && item.scrollIntoView) item.scrollIntoView({ block: 'nearest' });
    }
    post({ op: 'select', index: index });
  }
  $('query').addEventListener('input', function () { state.query = $('query').value; scheduleSearch(); });
  $('query').addEventListener('keydown', function (event) {
    if (event.key === 'Enter') { event.preventDefault(); submitSearch(true); }
  });
  $('platform').addEventListener('change', function () {
    state.platform = $('platform').value;
    submitSearch(true);
  });
  $('search').addEventListener('click', function () { submitSearch(true); });
  $('results').addEventListener('click', function (event) {
    var item = event.target.closest('[data-index]');
    if (item) select(Number(item.getAttribute('data-index')));
  });
  $('detail').addEventListener('click', function (event) {
    var action = event.target.closest('[data-action]');
    if (!action) return;
    var op = action.getAttribute('data-action');
    if (op === 'copy' || op === 'open') post({ op: op, index: state.selected });
  });
  $('docs').addEventListener('click', function () { post({ op: 'docs' }); });
  document.addEventListener('keydown', function (event) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    if (document.activeElement && document.activeElement.tagName === 'SELECT') return;
    var list = state.results || [];
    if (!list.length) return;
    var current = typeof state.selected === 'number' ? state.selected : 0;
    var next = event.key === 'ArrowDown'
      ? Math.min(list.length - 1, current + 1)
      : Math.max(0, current - 1);
    event.preventDefault();
    select(next, true);
  });
  openidea.onMessage(function (text) {
    try {
      var message = JSON.parse(text);
      if (message.type !== 'state') return;
      state = message;
      lang = (state.locale || 'en').toLowerCase().indexOf('zh') === 0 ? 'zh' : 'en';
      t = I18N[lang];
      if (state.status !== 'loading' && typeof state.query === 'string') {
        lastSubmitted = searchKey(state.query, state.platform || 'Any');
      }
      setBusy(state.status === 'loading');
      render();
      if (state.notice === 'copied') showToast(t.copied);
    } catch (error) { /* Ignore malformed messages. */ }
  });
  render();
})();
