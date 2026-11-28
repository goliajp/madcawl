// The Streams Standard's default readable and writable streams. The
// underlying source and sink, the queuing strategy, the reader options,
// the pipe options and the transform pair are given as any and
// converted by the implementation, as are the promises and nullable
// numbers the members give. Byte streams and BYOB readers, tee, async
// iteration, ReadableStream.from, TransformStream, the queuing strategy
// classes, WritableStreamDefaultController's signal and pipeTo's signal
// are not done yet; a promise-returning member called on another object
// throws, where Web IDL would give a rejected promise
[Exposed=*, Side]
interface ReadableStream {
  constructor(optional any underlyingSource, optional any strategy);
  readonly attribute boolean locked;
  [NewObject] any cancel(optional any reason);
  [NewObject] ReadableStreamDefaultReader getReader(optional any options);
  [RunsScript] ReadableStream pipeThrough(any transform, optional any options);
  [NewObject, RunsScript] any pipeTo(any destination, optional any options);
};

[Exposed=*, Side]
interface ReadableStreamDefaultReader {
  constructor(any stream);
  readonly attribute any closed;
  [NewObject, RunsScript] any read();
  [RunsScript] undefined releaseLock();
  [NewObject, RunsScript] any cancel(optional any reason);
};

[Exposed=*, Side]
interface ReadableStreamDefaultController {
  readonly attribute any desiredSize;
  [RunsScript] undefined close();
  [RunsScript] undefined enqueue(optional any chunk);
  [RunsScript] undefined error(optional any e);
};

[Exposed=*, Side]
interface WritableStream {
  constructor(optional any underlyingSink, optional any strategy);
  readonly attribute boolean locked;
  [NewObject, RunsScript] any abort(optional any reason);
  [NewObject, RunsScript] any close();
  [NewObject] WritableStreamDefaultWriter getWriter();
};

[Exposed=*, Side]
interface WritableStreamDefaultWriter {
  constructor(any stream);
  readonly attribute any closed;
  readonly attribute any desiredSize;
  readonly attribute any ready;
  [NewObject, RunsScript] any abort(optional any reason);
  [NewObject, RunsScript] any close();
  [RunsScript] undefined releaseLock();
  [NewObject, RunsScript] any write(optional any chunk);
};

[Exposed=*, Side]
interface WritableStreamDefaultController {
  [RunsScript] undefined error(optional any e);
};
