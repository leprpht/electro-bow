import { useStartupMarks } from "./profile";
import * as panel from "./styles/panel.css";
import * as freeze from "./styles/freeze.css";
import { InstrumentPanel } from "./components/InstrumentPanel";
import { Knob } from "./components/Knob";
import { SampleSlot } from "./components/SampleSlot";
import {
  globalIds,
  performanceIds,
  parameterInfo,
  slotControls,
  slotId,
  type ParameterId,
} from "./types";
import { usePluginState } from "./hooks/usePluginState";

const help: Record<string, string> = {
  gAttack: "Rise time of granular activity after a guitar attack.",
  gSustain: "Maintained generation intensity while playing.",
  gRelease: "Time for new grain generation to subside after playing.",
  gTail: "Decay time of existing grains.",
  gSensitivity: "Sensitivity to incoming guitar activity.",
  gAttackResponse: "Strength of the response to pick transients.",
  gDynamics: "Influence of playing level on granular activity.",
  gPersistence: "Time to hold activity before release begins.",
  GrainSize: "Duration of each grain.",
  Density: "Base number of grain events per second.",
  Position: "Center of the source region. Turning Position moves a frozen region.",
  Drift: "Travel around the selected region. Freeze pauses drift.",
  Overlap: "Stagger companion grains and broaden their windows.",
  Texture: "Variation in granular activity.",
  Release: "Multiplier of global Release for new grains in this sample.",
  Level: "Output level of this sample.",
};
function App() {
  const { state, initialized, connected, setParameter, setGesture } = usePluginState();
  useStartupMarks(connected);
  // Embedded controls become editable together once their restored values are known.
  if (!initialized) return null;
  const frozen = state.parameters.gFreeze >= 0.5;
  function knob(id: ParameterId, label: string, hint: string, accessibleLabel?: string) {
    return (
      <Knob
        key={id}
        id={id}
        label={label}
        description={help[hint]}
        accessibleLabel={accessibleLabel}
        value={state.parameters[id]}
        onChange={setParameter}
        onGesture={setGesture}
      />
    );
  }
  return (
    <InstrumentPanel>
      <section
        className={`grid h-[23%] shrink-0 grid-cols-[repeat(4,minmax(0,1fr))_.8fr] place-items-center px-[6.6%] pb-[1cqw] compact:h-auto compact:grid-cols-4 compact:gap-y-3 compact:px-0 compact:pb-4 ${panel.envelope}`}
        aria-label="Global envelope"
      >
        {globalIds.map((id) => knob(id, parameterInfo[id].name, id))}
        <button
          className={`relative flex cursor-pointer flex-col items-center justify-evenly compact:col-span-full compact:flex-row ${freeze.plate}`}
          type="button"
          data-parameter="gFreeze"
          role="switch"
          aria-label="Freeze"
          aria-checked={frozen}
          title="Sustain granular activity independently of the guitar"
          onClick={() => {
            setGesture("gFreeze", true);
            setParameter("gFreeze", frozen ? 0 : 1);
            setGesture("gFreeze", false);
          }}
        >
          <span>Freeze</span>
          <span
            className={`pointer-events-none relative block ${freeze.mechanism}`}
            aria-hidden="true"
          >
            <i className={freeze.socket} />
            <i className={freeze.bat} />
            <i className={freeze.lamp} />
          </span>
          <strong className="text-[.76em] font-semibold">{frozen ? "On" : "Off"}</strong>
        </button>
      </section>
      <div className="mx-[3.6%] grid h-[42.8%] shrink-0 grid-cols-2 gap-[.9cqw] compact:mx-0 compact:h-auto compact:grid-cols-1 compact:gap-3">
        {([0, 1] as const).map((slot) => (
          <SampleSlot
            key={slot}
            slot={slot}
            sample={state.samples[slot]}
            connected={connected}
            position={
              state.readCenters && state.readCenters[slot] >= 0
                ? 100 * state.readCenters[slot]
                : state.parameters[slotId(slot, "Position")]
            }
          >
            {slotControls.map((control) => {
              const id = slotId(slot, control);
              const label = parameterInfo[id].name.slice(2);
              return knob(id, label, control, `Sample ${slot === 0 ? "A" : "B"} ${label}`);
            })}
          </SampleSlot>
        ))}
      </div>
      <section
        className={`mx-[7%] grid min-h-0 flex-1 grid-cols-4 place-items-center pt-[.8cqw] compact:mx-0 compact:mt-4 compact:[&_label]:flex compact:[&_label]:min-h-[2.2em] compact:[&_label]:items-end ${panel.performance}`}
        aria-label="Guitar response"
      >
        {performanceIds.map((id) => knob(id, parameterInfo[id].name, id))}
      </section>
      <span className="sr-only" role="status" data-connection>
        {connected ? "Connected" : "Preview"}
      </span>
    </InstrumentPanel>
  );
}
export default App;
