import { Link } from "@tanstack/react-router";
import { ArrowLeft, Warning } from "@phosphor-icons/react";

import { EmptyState } from "@/components/page";
import { Button } from "@/components/ui/button";

export function ProjectNewBlocked({ title, hint }: { title: string; hint?: string }) {
  return (
    <EmptyState
      title={title}
      icon={<Warning aria-hidden="true" className="size-6" />}
      hint={hint}
      action={
        <Button asChild>
          <Link to="/apps">
            <ArrowLeft aria-hidden="true" />
            Back to apps
          </Link>
        </Button>
      }
    />
  );
}
