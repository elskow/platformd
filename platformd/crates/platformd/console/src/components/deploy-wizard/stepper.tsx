import { WizardStepperBar, type StepperItem } from "@/components/ui/wizard-stepper";

export function Stepper({
  step,
  deployment,
  canGoStep2,
  canGoStep3,
  onSelect,
}: {
  step: 1 | 2 | 3;
  deployment: string;
  canGoStep2: boolean;
  canGoStep3: boolean;
  onSelect: (next: 1 | 2 | 3) => void;
}) {
  const items: StepperItem<1 | 2 | 3>[] = [
    {
      id: 1,
      label: "Name",
      subtitle: deployment && step > 1 ? deployment : "Deployment slug",
      completed: step > 1 && canGoStep2,
      unlocked: true,
    },
    {
      id: 2,
      label: "Apps",
      subtitle: "Images & ports",
      completed: step > 2 && canGoStep3,
      unlocked: canGoStep2,
    },
    {
      id: 3,
      label: "Review",
      subtitle: "Validate & deploy",
      completed: false,
      unlocked: canGoStep3,
    },
  ];

  return <WizardStepperBar ariaLabel="Deployment steps" steps={items} current={step} onSelect={onSelect} />;
}
