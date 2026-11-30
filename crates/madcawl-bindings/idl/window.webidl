// The window's own objects: Location and History of the HTML Standard,
// Crypto of the Web Cryptography API. Each window has one of each, a side
// object the window holds; members not listed are not bound yet.

// href, toString and hash read and write the document's URL; the other
// URL parts are readonly here, as setting one would navigate. The
// standard's [LegacyUnforgeable] on these members is not acted on; the
// window's `location` itself is unforgeable
[Exposed=Window, Side]
interface Location {
  attribute DOMString href;
  readonly attribute DOMString origin;
  readonly attribute DOMString protocol;
  readonly attribute DOMString host;
  readonly attribute DOMString hostname;
  readonly attribute DOMString port;
  readonly attribute DOMString pathname;
  readonly attribute DOMString search;
  attribute DOMString hash;

  undefined assign(DOMString url);
  undefined replace(DOMString url);
  undefined reload();

  // the stringifier
  DOMString toString();
};

// The HTML Standard's Navigator: NavigatorID in the WebKit compatibility
// mode, its userAgent the string the embedder's requests carry;
// NavigatorLanguage, NavigatorOnLine, NavigatorCookies, javaEnabled and
// pdfViewerEnabled of NavigatorPlugins (plugins and mimeTypes are not
// bound yet), and NavigatorConcurrentHardware; maxTouchPoints of Pointer
// Events and webdriver of WebDriver, true as the page is under automation.
// cookieEnabled is true for a document that is not cookie-averse (an
// HTTP(S) URL, with a cookie store from the embedder), false otherwise,
// as for an opaque origin. languages, a FrozenArray<DOMString>, is given
// as any
[Exposed=Window, Side]
interface Navigator {
  readonly attribute DOMString appCodeName;
  readonly attribute DOMString appName;
  readonly attribute DOMString appVersion;
  readonly attribute DOMString platform;
  readonly attribute DOMString product;
  readonly attribute DOMString productSub;
  readonly attribute DOMString userAgent;
  readonly attribute DOMString vendor;
  readonly attribute DOMString vendorSub;
  readonly attribute DOMString language;
  readonly attribute any languages;
  readonly attribute boolean onLine;
  readonly attribute boolean cookieEnabled;
  boolean javaEnabled();
  readonly attribute boolean pdfViewerEnabled;
  readonly attribute unsigned long long hardwareConcurrency;
  readonly attribute long maxTouchPoints;
  readonly attribute boolean webdriver;
};

// CSSOM View's Screen. A windowless page's screen is its viewport: width
// and availWidth, height and availHeight are the viewport's size in CSS
// pixels, as the embedder gives it (`DomHost::set_viewport`); colorDepth
// and pixelDepth are the 24 every engine reports
[Exposed=Window, Side]
interface Screen {
  readonly attribute long availWidth;
  readonly attribute long availHeight;
  readonly attribute long width;
  readonly attribute long height;
  readonly attribute unsigned long colorDepth;
  readonly attribute unsigned long pixelDepth;
};

// scrollRestoration is not bound yet; go's delta has no written default,
// as undefined converts to the standard's 0
[Exposed=Window, Side]
interface History {
  readonly attribute unsigned long length;
  readonly attribute any state;
  undefined go(optional long delta);
  undefined back();
  undefined forward();
  undefined pushState(any data, DOMString unused, optional DOMString? url);
  undefined replaceState(any data, DOMString unused, optional DOMString? url);
};

// subtle is not bound yet; getRandomValues takes and returns an
// ArrayBufferView, checked by the implementation
[Exposed=*, Side]
interface Crypto {
  any getRandomValues(any array);
  DOMString randomUUID();
};

// The High Resolution Time Standard's Performance, with the Performance
// Timeline's entry getters and User Timing's marks and measures; it is
// not an EventTarget here. Marks and measures are the only entry types
// kept; the entry lists (sequence<PerformanceEntry>) are arrays, given
// as any. The options dictionaries and the (DOMString or
// PerformanceMeasureOptions) union are given as any; a null name for
// the entries to clear is read as one left out
[Exposed=*, Side]
interface Performance {
  double now();
  readonly attribute double timeOrigin;
  any getEntries();
  any getEntriesByType(DOMString type);
  any getEntriesByName(DOMString name, optional DOMString? type);

  [Throws] PerformanceMark mark(DOMString markName, optional any markOptions);
  undefined clearMarks(optional DOMString? markName);
  [Throws] PerformanceMeasure measure(DOMString measureName, optional any startOrMeasureOptions, optional DOMString? endMark);
  undefined clearMeasures(optional DOMString? measureName);
};

// The Performance Timeline's entry; the default toJSON gives an object
// of its four attributes, as [Default] object toJSON() does
[Exposed=*, Side]
interface PerformanceEntry {
  readonly attribute DOMString name;
  readonly attribute DOMString entryType;
  readonly attribute DOMHighResTimeStamp startTime;
  readonly attribute DOMHighResTimeStamp duration;
  any toJSON();
};

// User Timing's; the PerformanceMarkInit dictionary is given as any
[Exposed=*, Side]
interface PerformanceMark : PerformanceEntry {
  constructor(DOMString markName, optional any markOptions);
  readonly attribute any detail;
};

[Exposed=*, Side]
interface PerformanceMeasure : PerformanceEntry {
  readonly attribute any detail;
};

// The Performance Timeline's observer. No entry type is observed yet,
// marks and measures neither: its callback is never called and observe
// only checks its options. The callback and the PerformanceObserverInit
// dictionary are given as any, and reading the dictionary may run script;
// the static supportedEntryTypes is bound by hand (performance_observer.rs)
[Exposed=*, Side]
interface PerformanceObserver {
  constructor(any callback);
  [RunsScript] undefined observe(optional any options);
  undefined disconnect();
  any takeRecords();
};

// The HTML Standard's Storage, the window's localStorage and
// sessionStorage. A name on the prototype chain (a member, an
// Object.prototype method, one the page added) is no visible named
// property: reads find the prototype's, the names listed leave it out
// and a delete of it is ordinary. Setting an item past the quota is a
// QuotaExceededError
[Exposed=Window, Side]
interface Storage {
  readonly attribute unsigned long length;
  DOMString? key(unsigned long index);
  DOMString? getItem(DOMString key);
  [Throws] undefined setItem(DOMString key, DOMString value);
  undefined removeItem(DOMString key);
  undefined clear();
  getter DOMString (DOMString name);
  setter undefined (DOMString name, DOMString value);
  deleter undefined (DOMString name);
};
