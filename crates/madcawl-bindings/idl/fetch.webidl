// The Fetch Standard's Headers, Request and Response; fetch() itself is
// one of the window's functions. ByteString names and values are
// DOMStrings checked by the implementation; the HeadersInit, the
// RequestInit, the ResponseInit and the BodyInit are given as any and
// converted by it (a BodyInit as XMLHttpRequest's send converts one; a
// ReadableStream or FormData body is not bound yet). Headers'
// iterable<ByteString, ByteString> is the four operations it declares,
// entries also being its @@iterator. A body (ReadableStream?) is any.
// Request's integrity, keepalive, referrer, referrerPolicy, priority and
// duplex, and Response.json, are not bound yet
[Exposed=*, Side]
interface Headers {
  constructor(optional any init);
  undefined append(DOMString name, DOMString value);
  undefined delete(DOMString name);
  DOMString? get(DOMString name);
  any getSetCookie();
  boolean has(DOMString name);
  undefined set(DOMString name, DOMString value);
  any entries();
  any keys();
  any values();
  undefined forEach(any callback, optional any thisArg);
};

// RequestInfo is (Request or USVString), given as any
[Exposed=*, Side]
interface Request {
  constructor(any input, optional any init);
  readonly attribute DOMString method;
  readonly attribute USVString url;
  [SameObject] readonly attribute Headers headers;
  readonly attribute DOMString destination;
  readonly attribute DOMString mode;
  readonly attribute DOMString credentials;
  readonly attribute DOMString cache;
  readonly attribute DOMString redirect;
  readonly attribute AbortSignal signal;
  readonly attribute any body;
  readonly attribute boolean bodyUsed;
  [NewObject] Request clone();
  [NewObject] any arrayBuffer();
  [NewObject] any blob();
  [NewObject] any bytes();
  [NewObject] any json();
  [NewObject] any text();
};

// redirect's status is given as any, 302 when left out
[Exposed=*, Side]
interface Response {
  constructor(optional any body = null, optional any init);
  [NewObject] static Response error();
  [NewObject] static Response redirect(USVString url, optional any status);
  readonly attribute DOMString type;
  readonly attribute USVString url;
  readonly attribute boolean redirected;
  readonly attribute unsigned short status;
  readonly attribute boolean ok;
  readonly attribute DOMString statusText;
  [SameObject] readonly attribute Headers headers;
  readonly attribute any body;
  readonly attribute boolean bodyUsed;
  [NewObject] Response clone();
  [NewObject] any arrayBuffer();
  [NewObject] any blob();
  [NewObject] any bytes();
  [NewObject] any json();
  [NewObject] any text();
};
