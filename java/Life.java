package com.koltet.mctune;

import android.app.Activity;
import android.app.Application;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;

/**
 * Passes on what winit, which runs the app, doesn't: when the app is left, and when Android closes it.
 * build.rs compiles it and android.rs loads it.
 */
public final class Life implements Application.ActivityLifecycleCallbacks {
    /** In android.rs. */
    private static native void front(boolean front);

    public static void watch(Activity activity) {
        activity.getApplication().registerActivityLifecycleCallbacks(new Life());
    }

    @Override
    public void onActivityResumed(Activity a) {
        front(true);
    }

    @Override
    public void onActivityPaused(Activity a) {
        front(false);
    }

    // winit never returns when the activity is destroyed, so Android would wait for it forever, and it can't be
    // started twice in one process. So the process ends first, and opening the app again starts a new one.
    @Override
    public void onActivityPreDestroyed(Activity a) { // Android 10 or newer
        Process.killProcess(Process.myPid());
    }

    @Override
    public void onActivityStopped(Activity a) {
        if (Build.VERSION.SDK_INT < 29 && a.isFinishing()) {
            Process.killProcess(Process.myPid());
        }
    }

    @Override public void onActivityCreated(Activity a, Bundle b) {}
    @Override public void onActivityStarted(Activity a) {}
    @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
    @Override public void onActivityDestroyed(Activity a) {}
}
