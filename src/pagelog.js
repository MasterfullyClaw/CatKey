// Tells Cat Key's log when a small window's page got going, hit an error, or didn't start
// at all (a plain script, so it runs even when the page's own module can't load).
(function () {
  var T = window.__TAURI__;
  if (!T) return;
  var name = location.pathname.split('/').pop() || 'page';
  function log(m) { try { T.core.invoke('page_log', { msg: String(m).slice(0, 300) }); } catch (e) { /* nowhere to tell */ } }
  window.__pageLog = log;
  addEventListener('error', function (e) { log('error: ' + (e.message || e) + ' (' + String(e.filename || '').split('/').pop() + ':' + (e.lineno || 0) + ')'); });
  addEventListener('unhandledrejection', function (e) { log('unhandled: ' + ((e.reason && e.reason.message) || e.reason)); });
  setTimeout(function () {
    if (!window.__pageReady) log(name + ' not running after 5 s (' + document.readyState + ', fonts ' + (document.fonts ? document.fonts.status : '?') + ')');
  }, 5000);
})();
