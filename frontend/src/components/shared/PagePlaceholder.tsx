/**
 * Placeholder page used by the Phase 1 stub routes (Projects, Tasks,
 * Settings). One component, three uses — each later phase replaces the
 * page file, this component disappears.
 */
import { Construction } from "lucide-react";

import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";

export function PagePlaceholder({
  title,
  description,
  phase,
}: {
  title: string;
  description: string;
  phase: string;
}) {
  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-lg font-semibold">{title}</h2>
        <p className="text-sm text-muted-foreground">{description}</p>
      </div>
      <Card className="border-dashed">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Construction className="h-4 w-4 text-muted-foreground" />
            Not implemented yet
          </CardTitle>
          <CardDescription>{phase}</CardDescription>
        </CardHeader>
        <CardContent className="text-sm text-muted-foreground">
          The layout and navigation are ready; this module arrives in a later
          phase (see docs/ROADMAP.md).
        </CardContent>
      </Card>
    </div>
  );
}
