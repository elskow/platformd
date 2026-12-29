import { WizardStepperBar, type StepperItem } from "@/components/ui/wizard-stepper";

import { WIZARD_STEPS, type WizardStep } from "./types";

export function GithubWizardStepper({
  step,
  completed,
  unlocked,
  onSelect,
}: {
  step: WizardStep;
  completed: (id: WizardStep) => boolean;
  unlocked: (id: WizardStep) => boolean;
  onSelect: (id: WizardStep) => void;
}) {
  const items: StepperItem<WizardStep>[] = WIZARD_STEPS.map((item) => ({
    id: item.id,
    label: item.title,
    subtitle: item.subtitle,
    completed: completed(item.id),
    unlocked: unlocked(item.id),
  }));

  return (
    <WizardStepperBar
      ariaLabel="GitHub setup progress"
      steps={items}
      current={step}
      onSelect={onSelect}
      className="mb-6"
    />
  );
}
