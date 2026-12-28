// Minimal client shims. We do not load the official marketing/consent scripts.
window.hasConsentForVendor = function () { return true; };
window.hasConsentForPurpose = function () { return true; };
window.hasConsent = function () { return true; };
window.checkPixel = function () {};
window.default_phandler = function () {};
window.gtag = function () {};
window.dispatchEvent(new Event('consent.changed'));
window.resetCookieConsent = function () {};
window.offerwall = function () {};
window.flimmerkiste = function () { return 0; };
window.showHelpshift = function () {};
window.closeHelpshift = function () {};
if (typeof window.HelpshiftWidget === 'undefined') {
  window.HelpshiftWidget = function () {};
}
window.Didomi = window.Didomi || {
  onReady: function (cb) { try { cb(); } catch (_) {} },
  getUserStatus: function () { return { purposes: { consent: { enabled: [] } }, vendors: { consent: { enabled: [] } } }; }
};
