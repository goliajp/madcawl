// the part of the DOM Standard's IDL bound so far, as written there
// except where noted; members not listed are not bound yet
//
// [HostOps] marks the class whose table carries the host object
// callbacks; its subclasses inherit them
//
// [RunsScript] and [Throws] (not in the standard) mark a member that calls
// script itself (event listeners, a script element it connects or gives a
// src, a parser it writes to) or may throw where its declaration does not say

// [Targets] (not in the standard): its own objects are side objects,
// and its members take nodes and those as `this`
[Exposed=*, Targets]
interface EventTarget {
  constructor();

  // the options, a boolean or a dictionary, are read as any; [Atom]
  // (not in the standard) takes the type as an atom
  undefined addEventListener([Atom] DOMString type, EventListener? callback, optional any options);
  undefined removeEventListener([Atom] DOMString type, EventListener? callback, optional any options);
  [RunsScript] boolean dispatchEvent(Event event);
};

// from Web IDL; [ErrorPrototype] (not in the standard): its interface
// prototype object inherits from Error.prototype, as Web IDL says of it alone
[Exposed=*, Side, ErrorPrototype]
interface DOMException {
  constructor(optional DOMString message = "", optional DOMString name = "Error");
  readonly attribute DOMString name;
  readonly attribute DOMString message;
  readonly attribute unsigned short code;

  const unsigned short INDEX_SIZE_ERR = 1;
  const unsigned short DOMSTRING_SIZE_ERR = 2;
  const unsigned short HIERARCHY_REQUEST_ERR = 3;
  const unsigned short WRONG_DOCUMENT_ERR = 4;
  const unsigned short INVALID_CHARACTER_ERR = 5;
  const unsigned short NO_DATA_ALLOWED_ERR = 6;
  const unsigned short NO_MODIFICATION_ALLOWED_ERR = 7;
  const unsigned short NOT_FOUND_ERR = 8;
  const unsigned short NOT_SUPPORTED_ERR = 9;
  const unsigned short INUSE_ATTRIBUTE_ERR = 10;
  const unsigned short INVALID_STATE_ERR = 11;
  const unsigned short SYNTAX_ERR = 12;
  const unsigned short INVALID_MODIFICATION_ERR = 13;
  const unsigned short NAMESPACE_ERR = 14;
  const unsigned short INVALID_ACCESS_ERR = 15;
  const unsigned short VALIDATION_ERR = 16;
  const unsigned short TYPE_MISMATCH_ERR = 17;
  const unsigned short SECURITY_ERR = 18;
  const unsigned short NETWORK_ERR = 19;
  const unsigned short ABORT_ERR = 20;
  const unsigned short URL_MISMATCH_ERR = 21;
  const unsigned short QUOTA_EXCEEDED_ERR = 22;
  const unsigned short TIMEOUT_ERR = 23;
  const unsigned short INVALID_NODE_TYPE_ERR = 24;
  const unsigned short DATA_CLONE_ERR = 25;
};

// [Side] (not in the standard): its objects are host objects that are
// not nodes. The EventInit dictionary is read as any
[Exposed=*, Side]
interface Event {
  constructor(DOMString type, optional any eventInitDict);

  readonly attribute DOMString type;
  readonly attribute EventTarget? target;
  readonly attribute EventTarget? srcElement;
  readonly attribute EventTarget? currentTarget;
  sequence<EventTarget> composedPath();

  const unsigned short NONE = 0;
  const unsigned short CAPTURING_PHASE = 1;
  const unsigned short AT_TARGET = 2;
  const unsigned short BUBBLING_PHASE = 3;
  readonly attribute unsigned short eventPhase;

  undefined stopPropagation();
  attribute boolean cancelBubble;
  undefined stopImmediatePropagation();

  readonly attribute boolean bubbles;
  readonly attribute boolean cancelable;
  attribute boolean returnValue;
  undefined preventDefault();
  readonly attribute boolean defaultPrevented;
  readonly attribute boolean composed;

  readonly attribute boolean isTrusted;
  readonly attribute DOMHighResTimeStamp timeStamp;

  undefined initEvent(DOMString type, optional boolean bubbles = false, optional boolean cancelable = false);
};

[Exposed=*, Side]
interface AbortController {
  constructor();

  [SameObject] readonly attribute AbortSignal signal;

  [RunsScript] undefined abort(optional any reason);
};

// any's sequence<AbortSignal> is given as any
[Exposed=*, Side]
interface AbortSignal : EventTarget {
  [NewObject] static AbortSignal abort(optional any reason);
  [NewObject] static AbortSignal timeout([EnforceRange] unsigned long long milliseconds);
  [NewObject] static AbortSignal any(any signals);

  readonly attribute boolean aborted;
  readonly attribute any reason;
  [Throws] undefined throwIfAborted();

  attribute EventHandler onabort;
};

// the CustomEventInit dictionary is read as any
[Exposed=*, Side]
interface CustomEvent : Event {
  constructor(DOMString type, optional any eventInitDict);

  readonly attribute any detail;

  undefined initCustomEvent(DOMString type, optional boolean bubbles = false, optional boolean cancelable = false, optional any detail = null);
};

[Exposed=Window, HostOps]
interface Node : EventTarget {
  const unsigned short ELEMENT_NODE = 1;
  const unsigned short ATTRIBUTE_NODE = 2;
  const unsigned short TEXT_NODE = 3;
  const unsigned short PROCESSING_INSTRUCTION_NODE = 7;
  const unsigned short COMMENT_NODE = 8;
  const unsigned short DOCUMENT_NODE = 9;
  const unsigned short DOCUMENT_TYPE_NODE = 10;
  const unsigned short DOCUMENT_FRAGMENT_NODE = 11;
  readonly attribute unsigned short nodeType;
  readonly attribute DOMString nodeName;

  readonly attribute USVString baseURI;

  readonly attribute boolean isConnected;
  readonly attribute Document? ownerDocument;
  readonly attribute Node? parentNode;
  readonly attribute Element? parentElement;
  boolean hasChildNodes();
  [SameObject] readonly attribute NodeList childNodes;
  readonly attribute Node? firstChild;
  readonly attribute Node? lastChild;
  readonly attribute Node? previousSibling;
  readonly attribute Node? nextSibling;

  [CEReactions] attribute DOMString? nodeValue;
  [CEReactions, RunsScript] attribute DOMString? textContent;

  // a document is not cloned: NotSupportedError
  [CEReactions, NewObject, Throws] Node cloneNode(optional boolean deep = false);
  // otherNode is a Node or an Attr, which is no node here
  [Throws] boolean isEqualNode(any otherNode);
  [Targets, Throws] boolean isSameNode(any otherNode);

  const unsigned short DOCUMENT_POSITION_DISCONNECTED = 0x01;
  const unsigned short DOCUMENT_POSITION_PRECEDING = 0x02;
  const unsigned short DOCUMENT_POSITION_FOLLOWING = 0x04;
  const unsigned short DOCUMENT_POSITION_CONTAINS = 0x08;
  const unsigned short DOCUMENT_POSITION_CONTAINED_BY = 0x10;
  const unsigned short DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC = 0x20;
  // other is a Node or an Attr, which is no node here
  [Throws] unsigned short compareDocumentPosition(any other);
  boolean contains(Node? other);

  [CEReactions, RunsScript] Node insertBefore(Node node, Node? child);
  [CEReactions, RunsScript] Node appendChild(Node node);
  [CEReactions] Node removeChild(Node child);
};

[Exposed=Window]
interface Element : Node {
  readonly attribute DOMString? namespaceURI;
  readonly attribute DOMString? prefix;
  readonly attribute DOMString localName;
  readonly attribute DOMString tagName;

  [CEReactions] attribute DOMString id;
  [CEReactions] attribute DOMString className;
  [SameObject, PutForwards=value] readonly attribute DOMTokenList classList;
  // CSSOM's ElementCSSInlineStyle, which HTML, SVG and MathML elements
  // include: every element here
  [SameObject, PutForwards=cssText] readonly attribute CSSStyleDeclaration style;
  // the HTML Standard's HTMLOrSVGElement, which HTML, SVG and MathML
  // elements include: every element here
  [SameObject] readonly attribute DOMStringMap dataset;
  // the HTML Standard's: InnerHTML's innerHTML, and outerHTML; (TrustedHTML
  // or [LegacyNullToEmptyString] DOMString) in the standard, with no
  // trusted types here
  [CEReactions, RunsScript] attribute [LegacyNullToEmptyString] DOMString innerHTML;
  [CEReactions, RunsScript] attribute [LegacyNullToEmptyString] DOMString outerHTML;

  boolean hasAttributes();
  [SameObject] readonly attribute NamedNodeMap attributes;
  sequence<DOMString> getAttributeNames();
  DOMString? getAttribute(DOMString qualifiedName);
  DOMString? getAttributeNS(DOMString? namespace, DOMString localName);
  [CEReactions, RunsScript] undefined setAttribute(DOMString qualifiedName, DOMString value);
  // an attribute in no namespace or the XLink, XML or XMLNS namespace,
  // with no prefix or a known one; asking for another is a NotSupportedError
  [CEReactions, RunsScript] undefined setAttributeNS(DOMString? namespace, DOMString qualifiedName, DOMString value);
  [CEReactions] undefined removeAttribute(DOMString qualifiedName);
  [CEReactions] undefined removeAttributeNS(DOMString? namespace, DOMString localName);
  // the optional boolean is read as any, to tell a missing one from false
  [CEReactions, RunsScript] boolean toggleAttribute(DOMString qualifiedName, optional any force);
  boolean hasAttribute(DOMString qualifiedName);
  boolean hasAttributeNS(DOMString? namespace, DOMString localName);

  Attr? getAttributeNode(DOMString qualifiedName);
  Attr? getAttributeNodeNS(DOMString? namespace, DOMString localName);
  [CEReactions, RunsScript] Attr? setAttributeNode(Attr attr);
  [CEReactions, RunsScript] Attr? setAttributeNodeNS(Attr attr);
  [CEReactions] Attr removeAttributeNode(Attr attr);

  Element? closest(DOMString selectors);
  boolean matches(DOMString selectors);
  boolean webkitMatchesSelector(DOMString selectors); // legacy alias of matches

  HTMLCollection getElementsByTagName(DOMString qualifiedName);
  HTMLCollection getElementsByClassName(DOMString classNames);

  // the ChildNode and NonDocumentTypeChildNode mixins
  [CEReactions] undefined remove();
  readonly attribute Element? previousElementSibling;
  readonly attribute Element? nextElementSibling;

  // the ParentNode mixin
  [SameObject] readonly attribute HTMLCollection children;
  readonly attribute Element? firstElementChild;
  readonly attribute Element? lastElementChild;
  readonly attribute unsigned long childElementCount;
  // (Node or DOMString) is given as any: a node, or anything else as its string
  [CEReactions, RunsScript] undefined prepend(any... nodes);
  [CEReactions, RunsScript] undefined append(any... nodes);
  Element? querySelector(DOMString selectors);
  [NewObject] NodeList querySelectorAll(DOMString selectors);
};

[Exposed=Window]
interface Document : Node {
  [SameObject] readonly attribute DOMImplementation implementation;
  readonly attribute USVString URL;
  readonly attribute USVString documentURI;
  readonly attribute DOMString compatMode;
  readonly attribute DOMString characterSet;
  readonly attribute DOMString charset;
  readonly attribute DOMString inputEncoding;
  readonly attribute DOMString contentType;
  readonly attribute DocumentType? doctype;
  readonly attribute Element? documentElement;
  // the HTML Standard's, from its partial Document interface
  readonly attribute Element? currentScript;
  [PutForwards=href] readonly attribute Location? location;
  // USVString in the standard: the implementation converts the value
  attribute [LegacyNullToEmptyString] DOMString cookie;
  // HTMLElement in the standard, until it is bound
  [CEReactions] attribute Element? body;
  readonly attribute Element? head;
  // DocumentReadyState in the standard
  readonly attribute DOMString readyState;
  [CEReactions] attribute DOMString title;
  // WindowProxy? in the standard
  readonly attribute any defaultView;
  // the HTML Standard's (document_state.rs)
  boolean hasFocus();

  [NewObject] Element createElement(DOMString localName);
  [NewObject] Element createElementNS(DOMString? namespace, DOMString qualifiedName);
  [NewObject] DocumentFragment createDocumentFragment();
  [NewObject] Text createTextNode(DOMString data);
  [NewObject] Comment createComment(DOMString data);
  [NewObject] ProcessingInstruction createProcessingInstruction(DOMString target, DOMString data);
  [NewObject] Attr createAttribute(DOMString localName);
  // as Element's setAttributeNS, for the namespaces and prefixes kept
  [NewObject] Attr createAttributeNS(DOMString? namespace, DOMString qualifiedName);

  Element? getElementById(DOMString elementId);
  HTMLCollection getElementsByTagName(DOMString qualifiedName);
  HTMLCollection getElementsByClassName(DOMString classNames);

  // the legacy interface names of Event only, until more event
  // interfaces are bound
  [NewObject] Event createEvent(DOMString interface);

  // the ParentNode mixin
  [SameObject] readonly attribute HTMLCollection children;
  readonly attribute Element? firstElementChild;
  readonly attribute Element? lastElementChild;
  readonly attribute unsigned long childElementCount;
  // (Node or DOMString) is given as any: a node, or anything else as its string
  [CEReactions, RunsScript] undefined prepend(any... nodes);
  [CEReactions, RunsScript] undefined append(any... nodes);
  Element? querySelector(DOMString selectors);
  [NewObject] NodeList querySelectorAll(DOMString selectors);

  // one string, not the standard's variadic list, until variadic
  // arguments are bound
  [CEReactions, RunsScript] undefined write(DOMString text);
};

[Exposed=Window]
interface XMLDocument : Document {};

// [Side]: an object of its document, which it holds
[Exposed=Window, Side]
interface DOMImplementation {
  [NewObject] DocumentType createDocumentType(DOMString name, DOMString publicId, DOMString systemId);
  // the doctype, DocumentType? defaulting to null in the standard, is
  // given as any and converted by the implementation
  [NewObject] XMLDocument createDocument(DOMString? namespace, [LegacyNullToEmptyString] DOMString qualifiedName, optional any doctype);
  // the title is given as any, to tell a missing one from "undefined"
  [NewObject] Document createHTMLDocument(optional any title);
  boolean hasFeature();
};

[Exposed=Window]
interface DocumentFragment : Node {
  constructor();

  // the NonElementParentNode and ParentNode mixins
  Element? getElementById(DOMString elementId);
  [SameObject] readonly attribute HTMLCollection children;
  readonly attribute Element? firstElementChild;
  readonly attribute Element? lastElementChild;
  readonly attribute unsigned long childElementCount;
  // (Node or DOMString) is given as any: a node, or anything else as its string
  [CEReactions, RunsScript] undefined prepend(any... nodes);
  [CEReactions, RunsScript] undefined append(any... nodes);
  Element? querySelector(DOMString selectors);
  [NewObject] NodeList querySelectorAll(DOMString selectors);
};

[Exposed=Window]
interface CharacterData : Node {
  attribute [LegacyNullToEmptyString] DOMString data;
  readonly attribute unsigned long length;
  DOMString substringData(unsigned long offset, unsigned long count);
  undefined appendData(DOMString data);
  undefined insertData(unsigned long offset, DOMString data);
  undefined deleteData(unsigned long offset, unsigned long count);
  undefined replaceData(unsigned long offset, unsigned long count, DOMString data);

  // the ChildNode and NonDocumentTypeChildNode mixins
  [CEReactions] undefined remove();
  readonly attribute Element? previousElementSibling;
  readonly attribute Element? nextElementSibling;
};

[Exposed=Window]
interface Text : CharacterData {
  constructor(optional DOMString data = "");

  [NewObject] Text splitText(unsigned long offset);
  readonly attribute DOMString wholeText;
};

[Exposed=Window]
interface Comment : CharacterData {
  constructor(optional DOMString data = "");
};

[Exposed=Window]
interface ProcessingInstruction : CharacterData {
  readonly attribute DOMString target;
};

[Exposed=Window]
interface DocumentType : Node {
  readonly attribute DOMString name;
  readonly attribute DOMString publicId;
  readonly attribute DOMString systemId;
};

// [Side]: a collection is a side object; one from querySelectorAll is
// fixed, the others are live
[Exposed=Window, Side]
interface NodeList {
  getter Node? item(unsigned long index);
  readonly attribute unsigned long length;
  iterable<Node>;
};

[Exposed=Window, Side]
interface HTMLCollection {
  readonly attribute unsigned long length;
  getter Element? item(unsigned long index);
  getter Element? namedItem(DOMString name);
};

// toggle's optional force is given as any, so that leaving it out is
// told from false; the stringifier is the toString operation
[Exposed=Window, Side]
interface DOMTokenList {
  readonly attribute unsigned long length;
  getter DOMString? item(unsigned long index);
  boolean contains(DOMString token);
  [CEReactions] undefined add(DOMString... tokens);
  [CEReactions] undefined remove(DOMString... tokens);
  [CEReactions] boolean toggle(DOMString token, optional any force);
  [CEReactions] boolean replace(DOMString token, DOMString newToken);
  boolean supports(DOMString token);
  [CEReactions] attribute DOMString value;
  DOMString toString();
  iterable<DOMString>;
};
