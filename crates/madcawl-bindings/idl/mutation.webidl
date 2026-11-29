// the DOM Standard's mutation observers (mutation.rs), as written there
// except where noted
//
// The changes one operation makes to a parent's children (innerHTML,
// textContent, a fragment's insertion, append of several nodes) are one
// record, as there. The callback and the MutationObserverInit dictionary
// are read as any, and reading the dictionary may run script and change
// the tree; takeRecords returns an array
[Exposed=Window, Side]
interface MutationObserver {
  constructor(any callback);
  [RunsScript] undefined observe(Node target, optional any options);
  undefined disconnect();
  any takeRecords();
};

[Exposed=Window, Side]
interface MutationRecord {
  readonly attribute DOMString type;
  readonly attribute Node target;
  readonly attribute NodeList addedNodes;
  readonly attribute NodeList removedNodes;
  readonly attribute Node? previousSibling;
  readonly attribute Node? nextSibling;
  readonly attribute DOMString? attributeName;
  readonly attribute DOMString? attributeNamespace;
  readonly attribute DOMString? oldValue;
};
