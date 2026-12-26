package com.koltet.mctune;

import android.app.Activity;
import android.app.Application;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.os.Bundle;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.UUID;

/**
 * Hands newer releases to Android's installer. In Java because the installer answers to a BroadcastReceiver,
 * which JNI can't subclass. build.rs compiles it and android.rs loads it.
 */
public final class Updater extends BroadcastReceiver implements Application.ActivityLifecycleCallbacks {
    private static final String RELEASES = "https://github.com/koltet/mctune/releases/";

    // Unguessable, as before Android 13 any app can send to this receiver.
    private final String action = "com.koltet.mctune." + UUID.randomUUID();
    private final Activity activity;
    // Used on the UI thread only.
    private boolean visible = true;
    private PackageInstaller.Session ready; // downloaded, not yet handed over
    private Intent confirm; // Android's own dialog, not yet shown

    public Updater(Activity activity) {
        this.activity = activity;
    }

    /** The newest release's tag. */
    public static String latest() throws IOException {
        HttpURLConnection c = open(RELEASES + "latest");
        c.setRequestMethod("HEAD");
        c.getResponseCode(); // follows the redirect to .../releases/tag/v1.2.3
        String path = c.getURL().getPath();
        c.disconnect();
        return path.substring(path.lastIndexOf('/') + 1);
    }

    private static HttpURLConnection open(String url) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setRequestProperty("User-Agent", "McTune"); // the default one names the phone's model
        c.setConnectTimeout(15000);
        c.setReadTimeout(15000);
        return c;
    }

    /** Downloads the release and installs it. */
    public void install(String tag) throws IOException {
        InputStream in = open(RELEASES + "download/" + tag + "/mctune.apk").getInputStream();
        PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
        for (PackageInstaller.SessionInfo old : installer.getMySessions()) {
            installer.abandonSession(old.getSessionId());
        }
        PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(activity.getPackageName());
        if (Build.VERSION.SDK_INT >= 31) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        PackageInstaller.Session session = installer.openSession(installer.createSession(params));
        try (InputStream from = in; OutputStream to = session.openWrite("mctune.apk", 0, -1)) {
            byte[] buffer = new byte[65536];
            for (int n; (n = from.read(buffer)) > 0; ) {
                to.write(buffer, 0, n);
            }
            session.fsync(to);
        }

        Application app = activity.getApplication();
        app.registerReceiver(this, new IntentFilter(action), Build.VERSION.SDK_INT >= 33 ? Context.RECEIVER_NOT_EXPORTED : 0);
        app.registerActivityLifecycleCallbacks(this);
        // Android 12 to 16 need no tap once McTune may install apps; Android 17 wants target SDK 35 for that.
        boolean silent = Build.VERSION.SDK_INT >= 31 && Build.VERSION.SDK_INT <= 36
                && activity.getPackageManager().canRequestPackageInstalls();
        activity.runOnUiThread(() -> {
            ready = session;
            // A silent update closes the app, so it waits until the user leaves; a dialog needs the app in front.
            if (!silent || !visible) {
                commit();
            }
        });
    }

    private void commit() {
        // Auto-update may have been turned off in settings since the download began; android.rs writes this file.
        if (ready == null || new File(activity.getFilesDir(), "no-auto-update").exists()) {
            return;
        }
        // Mutable, as the installer adds its answer to it.
        int flags = Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0;
        Intent answer = new Intent(action).setPackage(activity.getPackageName());
        try {
            ready.commit(PendingIntent.getBroadcast(activity, 0, answer, flags).getIntentSender());
        } catch (RuntimeException e) {
            // The next launch tries again.
        }
        ready = null;
    }

    private void showConfirm() {
        if (confirm == null || !visible) {
            return;
        }
        try {
            activity.startActivity(confirm);
        } catch (RuntimeException e) {
            // The next launch tries again.
        }
        confirm = null;
    }

    @Override
    @SuppressWarnings("deprecation") // the replacement needs Android 13
    public void onReceive(Context context, Intent intent) {
        if (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, 0) == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            confirm = intent.getParcelableExtra(Intent.EXTRA_INTENT);
            showConfirm();
        }
    }

    @Override
    public void onActivityResumed(Activity a) {
        visible = true;
        showConfirm();
    }

    @Override
    public void onActivityStopped(Activity a) {
        visible = false;
        commit();
    }

    @Override public void onActivityCreated(Activity a, Bundle b) {}
    @Override public void onActivityStarted(Activity a) {}
    @Override public void onActivityPaused(Activity a) {}
    @Override public void onActivitySaveInstanceState(Activity a, Bundle b) {}
    @Override public void onActivityDestroyed(Activity a) {}
}
