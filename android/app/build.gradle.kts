import org.apache.tools.ant.taskdefs.condition.Os

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ksp)
    alias(libs.plugins.hilt.android)
}

android {
    namespace = "com.turbotransfer"
    compileSdk = 34

    val appVersionName = project.findProperty("versionName") as? String ?: "0.2.10"
    val appVersionCode = (project.findProperty("versionCode") as? String)?.toIntOrNull() ?: 18

    defaultConfig {
        applicationId = "com.turbotransfer"
        minSdk = 26
        targetSdk = 34
        versionCode = appVersionCode
        versionName = appVersionName

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        vectorDrawables { useSupportLibrary = true }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(
                    getDefaultProguardFile("proguard-android-optimize.txt"),
                    "proguard-rules.pro"
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { compose = true }
    packaging { resources { excludes += "/META-INF/{AL2.0,LGPL2.1}" } }
    sourceSets { getByName("main") { jniLibs.srcDirs("src/main/jniLibs") } }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.ui)
    implementation(libs.androidx.ui.graphics)
    implementation(libs.androidx.ui.tooling.preview)
    implementation(libs.androidx.material3)
    implementation("androidx.compose.material:material-icons-extended")
    implementation("net.java.dev.jna:jna:5.14.0@aar")

    // Hilt & Architecture Components
    implementation(libs.hilt.android)
    ksp(libs.hilt.compiler)
    implementation(libs.androidx.hilt.navigation.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)

    debugImplementation(libs.androidx.ui.tooling)

    testImplementation("junit:junit:4.13.2")
    testImplementation("net.java.dev.jna:jna:5.14.0")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.8.1")
}

tasks.register<Exec>("buildRustPhone") {
    group = "build"
    description = "Compiles native Rust core on connected Snapdragon 8 Elite via ADB"
    workingDir = rootDir.parentFile
    if (Os.isFamily(Os.FAMILY_WINDOWS)) {
        commandLine(
                "powershell.exe",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                "tools/phone-builder.ps1",
                "build-core"
        )
    } else {
        commandLine("bash", "tools/phone-builder.sh", "build-core")
    }
}
