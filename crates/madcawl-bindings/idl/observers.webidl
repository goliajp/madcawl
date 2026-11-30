// IntersectionObserver and ResizeObserver (observe.rs), updated at the
// rendering step of the animation frame clock, after the frame's
// callbacks, from the layout of `geometry.rs`.
//
// The callbacks, the option dictionaries and `root` (Element or
// Document) are read as any; thresholds, takeRecords and the box sizes
// return arrays, a new one each read; ResizeObserverEntry's
// devicePixelContentBoxSize is the content box in device pixels as the
// viewport's scale gives it. IntersectionObserverEntry has no
// constructor yet
[Exposed=Window, Side]
interface IntersectionObserver {
  constructor(any callback, optional any options);
  readonly attribute any root;
  readonly attribute DOMString rootMargin;
  readonly attribute DOMString scrollMargin;
  readonly attribute any thresholds;
  readonly attribute long delay;
  readonly attribute boolean trackVisibility;
  undefined observe(Element target);
  undefined unobserve(Element target);
  undefined disconnect();
  any takeRecords();
};

[Exposed=Window, Side]
interface IntersectionObserverEntry {
  readonly attribute double time;
  readonly attribute DOMRectReadOnly? rootBounds;
  readonly attribute DOMRectReadOnly boundingClientRect;
  readonly attribute DOMRectReadOnly intersectionRect;
  readonly attribute boolean isIntersecting;
  readonly attribute boolean isVisible;
  readonly attribute double intersectionRatio;
  readonly attribute Element target;
};

[Exposed=Window, Side]
interface ResizeObserver {
  constructor(any callback);
  undefined observe(Element target, optional any options);
  undefined unobserve(Element target);
  undefined disconnect();
};

[Exposed=Window, Side]
interface ResizeObserverEntry {
  readonly attribute Element target;
  readonly attribute DOMRectReadOnly contentRect;
  readonly attribute any borderBoxSize;
  readonly attribute any contentBoxSize;
  readonly attribute any devicePixelContentBoxSize;
};

[Exposed=Window, Side]
interface ResizeObserverSize {
  readonly attribute unrestricted double inlineSize;
  readonly attribute unrestricted double blockSize;
};
