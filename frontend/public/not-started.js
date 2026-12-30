// Says something when the program itself cannot start, for example in a browser that is too old for it. An empty
// page would say nothing. Written for old browsers, so it is no module and nothing changes it.
window.setTimeout(function () {
  var root = document.getElementById('root');
  if (!root || root.getAttribute('data-started')) return;
  root.innerHTML =
    '<h1>Growth OS did not start</h1>' +
    '<p>Load the page again. If it stays like this, update your browser, or open the page in another one.</p>';
}, 8000);
