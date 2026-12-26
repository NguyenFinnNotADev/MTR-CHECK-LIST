// Runs before the app loads, so the splash screen already has the right colours.
try { document.documentElement.dataset.theme = localStorage.getItem('mtr-theme') || 'light'; } catch { /* default look */ }
