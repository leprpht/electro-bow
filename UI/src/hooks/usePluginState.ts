import { mark, count, profiling } from "../profile";
import { useCallback, useLayoutEffect, useRef, useState } from "react";
import {
  getPluginState,
  hasNativeBridge,
  subscribeToState,
  updateGesture,
  updateParameter,
} from "../juce";
import { defaultState, type ParameterId, type PluginState } from "../types";

/** Native state arrives in freshly decoded objects. Only equal, validated fields
 * may be skipped. Read position, progress, errors and revisions all affect the UI. */
function sameFields<T extends object>(a: T, b: T) {
  return (Object.keys(a) as (keyof T)[]).every((key) => a[key] === b[key]);
}

export function usePluginState() {
  const [state, setState] = useState<PluginState | null>(() =>
    hasNativeBridge() ? null : defaultState,
  );
  const [connected, setConnected] = useState(false);
  const gestures = useRef(new Set<ParameterId>());

  useLayoutEffect(() => {
    if (!hasNativeBridge()) return;
    mark("bridge-available");
    let mounted = true;
    let receivedEvent = false;
    function receive(next: PluginState) {
      if (!mounted) return;
      setState((current) => {
        if (!current) return next;
        // Preserve optimistic values only for parameters inside active host gestures.
        const parameters = { ...next.parameters };
        for (const id of gestures.current) parameters[id] = current.parameters[id];
        if (
          sameFields(current.parameters, parameters) &&
          current.readCenters?.[0] === next.readCenters?.[0] &&
          current.readCenters?.[1] === next.readCenters?.[1] &&
          sameFields(current.samples[0], next.samples[0]) &&
          sameFields(current.samples[1], next.samples[1])
        )
          return current;
        return { ...next, parameters };
      });
      setConnected(true);
    }
    const unsubscribe = subscribeToState((next) => {
      if (profiling) count("state-event");
      receivedEvent = true;
      receive(next);
    });
    mark("state-request");
    void getPluginState()
      .then((next) => {
        mark("state-response");
        if (next && !receivedEvent) receive(next);
      })
      .catch(() => undefined);
    const active = gestures.current;
    return () => {
      mounted = false;
      unsubscribe();
      for (const id of active) void updateGesture(id, false).catch(() => undefined);
      active.clear();
    };
  }, []);
  const setParameter = useCallback((id: ParameterId, value: number) => {
    setState((current) =>
      current && current.parameters[id] !== value
        ? { ...current, parameters: { ...current.parameters, [id]: value } }
        : current,
    );
    if (hasNativeBridge()) void updateParameter(id, value).catch(() => setConnected(false));
  }, []);
  const setGesture = useCallback((id: ParameterId, active: boolean) => {
    if (active) gestures.current.add(id);
    else gestures.current.delete(id);
    if (hasNativeBridge()) void updateGesture(id, active).catch(() => setConnected(false));
  }, []);
  return {
    state: state ?? defaultState,
    initialized: state !== null,
    connected,
    setParameter,
    setGesture,
  };
}
