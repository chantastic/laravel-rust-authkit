import { Head, Link, usePage } from '@inertiajs/react';

import type { SharedProps, User } from '../types';

interface Props {
    workos: {
        userId: string | null;
        sessionId: string | null;
        organizationId: string | null;
    };
}

export default function Dashboard({ workos }: Props) {
    const user = usePage<SharedProps>().props.auth.user!;

    return (
        <>
            <Head title="Dashboard" />
            <div className="min-h-screen bg-[#FDFDFC] text-[#1b1b18]">
                <header className="flex items-center justify-between border-b border-[#19140035] px-6 py-4">
                    <Link href="/" className="text-sm font-medium">
                        Laravel for Rust × WorkOS AuthKit
                    </Link>
                    <Link
                        href="/logout"
                        method="post"
                        as="button"
                        className="rounded-sm border border-[#19140035] px-4 py-1.5 text-sm hover:border-[#1915014a]"
                    >
                        Log out
                    </Link>
                </header>

                <main className="mx-auto flex max-w-2xl flex-col gap-8 px-6 py-12">
                    <section className="flex items-center gap-4">
                        <Avatar user={user} />
                        <div>
                            <h1 className="text-xl font-semibold">Hello, {user.name}</h1>
                            <p className="text-sm text-[#706f6c]">{user.email}</p>
                        </div>
                    </section>

                    <section className="rounded-lg border border-[#19140035] p-6">
                        <h2 className="mb-4 text-sm font-medium">Signed in with WorkOS AuthKit</h2>
                        <dl className="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-2 text-sm">
                            <Row label="WorkOS user" value={workos.userId} />
                            <Row label="AuthKit session" value={workos.sessionId} />
                            <Row label="Organization" value={workos.organizationId} />
                            <Row label="Email verified" value={user.email_verified_at ? 'Yes' : 'No'} />
                            <Row label="Local user ID" value={String(user.id)} />
                        </dl>
                    </section>
                </main>
            </div>
        </>
    );
}

function Avatar({ user }: { user: User }) {
    if (user.avatar) {
        return <img src={user.avatar} alt="" className="size-14 rounded-full" />;
    }

    return (
        <div className="flex size-14 items-center justify-center rounded-full bg-[#1b1b18] text-lg font-medium text-white">
            {user.name.charAt(0).toUpperCase()}
        </div>
    );
}

function Row({ label, value }: { label: string; value: string | null }) {
    return (
        <>
            <dt className="text-[#706f6c]">{label}</dt>
            <dd className="font-mono break-all">{value ?? '—'}</dd>
        </>
    );
}
