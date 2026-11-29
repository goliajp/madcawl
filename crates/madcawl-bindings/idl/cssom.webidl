// CSSOM's declaration block of an element's style attribute. The
// attributes of the supported properties, one for each of their names,
// are put on the prototype when the window is installed. The indexed
// getter gives no property past the end, item the empty string.
// parentRule is null: no rule is bound
[Exposed=Window, Side]
interface CSSStyleDeclaration {
  [CEReactions] attribute DOMString cssText;
  readonly attribute unsigned long length;
  getter DOMString item(unsigned long index);
  DOMString getPropertyValue(DOMString property);
  DOMString getPropertyPriority(DOMString property);
  [CEReactions] undefined setProperty(DOMString property, [LegacyNullToEmptyString] DOMString value, optional [LegacyNullToEmptyString] DOMString priority = "");
  [CEReactions] DOMString removeProperty(DOMString property);
  readonly attribute any parentRule;
  [CEReactions] attribute [LegacyNullToEmptyString] DOMString cssFloat;
};

// CSSOM View's MediaQueryList, which window.matchMedia makes: media is
// the query list serialized, and matches evaluates it against the
// host's viewport each time it is read. addListener and removeListener
// are the legacy forms of adding and removing a change listener
[Exposed=Window, Side]
interface MediaQueryList : EventTarget {
  readonly attribute DOMString media;
  readonly attribute boolean matches;
  undefined addListener(EventListener? callback);
  undefined removeListener(EventListener? callback);
  attribute EventHandler onchange;
};

// the MediaQueryListEventInit dictionary is read as any
[Exposed=Window, Side]
interface MediaQueryListEvent : Event {
  constructor(DOMString type, optional any eventInitDict);
  readonly attribute DOMString media;
  readonly attribute boolean matches;
};

// CSSOM's style sheets of the document's <style> elements and of its
// <link rel=stylesheet> elements whose sheet has loaded, in tree order
// (sheets.rs). The list is live. An element's sheet is replaced by a new
// one when the element names another or leaves the document; the old one
// keeps its rules and has a null ownerNode. title and media read the
// element while the sheet is its, and what it had when it stopped being
// so after. parentStyleSheet and ownerRule are null: @import rules load no
// sheet. disabled takes the sheet out of the cascade the document's
// computed styles come from
partial interface Document {
  [SameObject] readonly attribute StyleSheetList styleSheets;
};

[Exposed=Window, Side]
interface StyleSheetList {
  getter CSSStyleSheet? item(unsigned long index);
  readonly attribute unsigned long length;
};

[Exposed=Window, Side]
interface StyleSheet {
  readonly attribute DOMString type;
  readonly attribute DOMString? href;
  readonly attribute Node? ownerNode;
  readonly attribute CSSStyleSheet? parentStyleSheet;
  readonly attribute DOMString? title;
  [SameObject] readonly attribute MediaList media;
  attribute boolean disabled;
};

[Exposed=Window, Side]
interface CSSStyleSheet : StyleSheet {
  readonly attribute any ownerRule;
  [SameObject] readonly attribute CSSRuleList cssRules;
};

// the sheet's media serialized, split at the commas outside parentheses;
// read-only here
[Exposed=Window, Side]
interface MediaList {
  readonly attribute DOMString mediaText;
  readonly attribute unsigned long length;
  getter DOMString? item(unsigned long index);
  DOMString toString();
};

// a sheet's top-level rules, read-only: no insertRule or deleteRule
[Exposed=Window, Side]
interface CSSRuleList {
  getter CSSRule? item(unsigned long index);
  readonly attribute unsigned long length;
};

// a rule's text is its sheet's rule serialized (madcawl-css rule_text); a
// rule is one object per sheet and index, and a sheet's rules never change,
// as a new sheet is made when the element's source does
[Exposed=Window, Side]
interface CSSRule {
  const unsigned short STYLE_RULE = 1;
  const unsigned short CHARSET_RULE = 2;
  const unsigned short IMPORT_RULE = 3;
  const unsigned short MEDIA_RULE = 4;
  const unsigned short FONT_FACE_RULE = 5;
  const unsigned short PAGE_RULE = 6;
  const unsigned short KEYFRAMES_RULE = 7;
  const unsigned short KEYFRAME_RULE = 8;
  const unsigned short MARGIN_RULE = 9;
  const unsigned short NAMESPACE_RULE = 10;
  const unsigned short COUNTER_STYLE_RULE = 11;
  const unsigned short SUPPORTS_RULE = 12;
  const unsigned short FONT_FEATURE_VALUES_RULE = 14;
  readonly attribute DOMString cssText;
  readonly attribute unsigned short type;
  readonly attribute any parentRule;
  readonly attribute CSSStyleSheet? parentStyleSheet;
};

[Exposed=Window, Side]
interface CSSStyleRule : CSSRule {
  readonly attribute DOMString selectorText;
};
