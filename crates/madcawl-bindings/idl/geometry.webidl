// Geometry Interfaces' rectangles and CSSOM View's geometry of elements
// (geometry.rs), read from the document's layout, laid out again when
// the document, its stylesheets or the viewport changed since. Nothing
// scrolls here: the viewport and every element are at their origin, so
// scrollTop and scrollLeft read 0 and setting them does nothing.
//
// The constructors' numbers are optional unrestricted doubles defaulting
// to 0 in the standard, read as any; toJSON returns a plain object;
// DOMRectReadOnly.fromRect and DOMRect.fromRect are not bound yet
[Exposed=Window, Side]
interface DOMRectReadOnly {
  constructor(optional any x, optional any y, optional any width, optional any height);
  readonly attribute unrestricted double x;
  readonly attribute unrestricted double y;
  readonly attribute unrestricted double width;
  readonly attribute unrestricted double height;
  readonly attribute unrestricted double top;
  readonly attribute unrestricted double right;
  readonly attribute unrestricted double bottom;
  readonly attribute unrestricted double left;
  any toJSON();
};

[Exposed=Window, Side]
interface DOMRect : DOMRectReadOnly {
  constructor(optional any x, optional any y, optional any width, optional any height);
  attribute unrestricted double x;
  attribute unrestricted double y;
  attribute unrestricted double width;
  attribute unrestricted double height;
};

[Exposed=Window, Side]
interface DOMRectList {
  readonly attribute unsigned long length;
  getter DOMRect? item(unsigned long index);
};

// GetRootNodeOptions is read as any; with no shadow trees, composed
// changes nothing
partial interface Node {
  Node getRootNode(optional any options);
};

partial interface Element {
  DOMRectList getClientRects();
  [NewObject] DOMRect getBoundingClientRect();
  attribute unrestricted double scrollTop;
  attribute unrestricted double scrollLeft;
  readonly attribute long scrollWidth;
  readonly attribute long scrollHeight;
  readonly attribute long clientTop;
  readonly attribute long clientLeft;
  readonly attribute long clientWidth;
  readonly attribute long clientHeight;
};

partial interface HTMLElement {
  readonly attribute Element? offsetParent;
  readonly attribute long offsetTop;
  readonly attribute long offsetLeft;
  readonly attribute long offsetWidth;
  readonly attribute long offsetHeight;
};
